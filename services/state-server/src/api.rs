//! The protocol in `schemas/state-api.yaml`.

use std::sync::Arc;
use std::time::Duration;

use axum::body::{Body, to_bytes};
use axum::extract::{FromRequestParts, Path, Query, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderName, StatusCode, header};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use futures_util::stream::unfold;
use qordia_adapter_http::Access;
use qordia_auth::Claims;
use qordia_core::{Clock, CoreError, Limit};
use qordia_types::state_v1::{Capabilities, DocumentEntry, DocumentPage, StateDocument};
use qordia_workspace::{
    Etag, Expected, Key, Member, Place, PlatformId, StateStore, StoreError, UserKey, from_segment,
    list_first, put, read_first,
};
use serde::Deserialize;
use tokio::sync::Semaphore;
use tokio::time::{Instant, timeout_at};

use crate::audit::{Asked, Change, Records};
use crate::changes::Listeners;
use crate::desks::Desks;
use crate::refusal::Refusal;
use crate::seen::Seen;

/// How long one stream of changes lasts at most.
const STREAM: Duration = Duration::from_hours(1);

struct Service {
    /// Names the documents in `store`.
    id: String,
    store: Arc<dyn StateStore>,
    access: Arc<Access>,
    desks: Desks,
    listeners: Listeners,
    seen: Arc<Seen>,
    records: Records,
    /// A permit for each write and delete under way.
    changing: Arc<Semaphore>,
}

type Shared = State<Arc<Service>>;

/// The service for the documents in `store`, which are named `id`, with the roles of `desks` and
/// `records` of what is written and deleted.
pub(crate) fn router(
    id: String,
    store: Arc<dyn StateStore>,
    access: Access,
    desks: Desks,
    records: Records,
    clock: Arc<dyn Clock>,
) -> Router {
    let service = Service {
        seen: Arc::new(Seen::new(id.clone(), clock)),
        id,
        store,
        access: Arc::new(access),
        desks,
        listeners: Listeners::default(),
        records,
        changing: Arc::new(Semaphore::new(Limit::QueueDepth.max())),
    };
    let document = get(read).put(write).delete(remove);
    Router::new()
        .route("/v1/capabilities", get(capabilities))
        .route("/v1/{desk}/events", get(events))
        .route("/v1/{desk}/{scope}/{kind}", get(list))
        .route("/v1/{desk}/{scope}/{kind}/{key}", document)
        .with_state(Arc::new(service))
}

impl Service {
    /// Does `work` on the store, which blocks.
    async fn with<T: Send + 'static>(
        &self,
        work: impl FnOnce(&dyn StateStore) -> Result<T, Refusal> + Send + 'static,
    ) -> Result<T, Refusal> {
        let store = Arc::clone(&self.store);
        let done = tokio::task::spawn_blocking(move || work(&*store)).await;
        done.map_err(|error| StoreError::unavailable(&error))?
    }

    /// Keeps that `user` uses `desk`. The request does not wait for this.
    fn note(&self, desk: &PlatformId, user: &UserKey) {
        let Some(visit) = self.seen.visit(desk, user) else {
            return;
        };
        let (seen, store) = (Arc::clone(&self.seen), Arc::clone(&self.store));
        let _on_its_own = tokio::task::spawn_blocking(move || seen.keep(&*store, &visit));
    }

    /// The place that the path and the `role` of a request name, and who `user` is on its desk.
    fn place(
        &self,
        user: User,
        [desk, scope, kind]: [&str; 3],
        role: Option<&str>,
    ) -> Result<(Place, Member), Refusal> {
        let desk = parsed("the desk", desk, PlatformId::parse)?;
        self.note(&desk, &user.key);
        let member = self.desks.member(&desk, &user.claims);
        let place = Place::at(desk, user.key, scope, kind, role).ok_or(Refusal::NoPlace)?;
        Ok((place, member))
    }

    /// The document that a request names, likewise.
    fn document(
        &self,
        user: User,
        [desk, scope, kind, key]: &[String; 4],
        role: Option<&str>,
    ) -> Result<(Place, Key, Member), Refusal> {
        let (place, member) = self.place(user, [desk, scope, kind], role)?;
        Ok((place, parsed("the key", key, Key::parse)?, member))
    }
}

/// Who sent a request, by their access token.
struct User {
    key: UserKey,
    /// Their id at the sign-in provider (`sub`), as audit records name them.
    id: String,
    /// How much longer the token is good.
    lasts: Duration,
    claims: Claims,
}

impl FromRequestParts<Arc<Service>> for User {
    type Rejection = Refusal;

    async fn from_request_parts(
        parts: &mut Parts,
        service: &Arc<Service>,
    ) -> Result<Self, Refusal> {
        let (bearer, claims) = service.access.user(&parts.headers).await?;
        Ok(Self {
            key: UserKey::of(service.access.issuer(), &bearer.user),
            id: bearer.user,
            lasts: bearer.lasts,
            claims,
        })
    }
}

/// `what` of a URL, a desk or a key in base64url. One that is too long is malformed here, as the
/// URL names no document.
fn parsed<T>(
    what: &str,
    text: &str,
    parse: fn(&str) -> Result<T, CoreError>,
) -> Result<T, Refusal> {
    let text = from_segment(text);
    let text = text.ok_or_else(|| Refusal::Url(format!("{what} is not base64url")))?;
    parse(&text).map_err(|error| Refusal::Url(format!("{what}: {error}")))
}

async fn capabilities(State(service): Shared, _: User) -> Json<Capabilities> {
    Json(Capabilities {
        id: service.id.clone(),
        live: true,
        team_roles: Some(service.desks.any()),
    })
}

/// What a request asks of a place.
#[derive(Deserialize)]
struct Which {
    /// Where a list goes on.
    after: Option<String>,
    role: Option<String>,
}

async fn list(
    State(service): Shared,
    user: User,
    Path([desk, scope, kind]): Path<[String; 3]>,
    Query(Which { after, role }): Query<Which>,
) -> Result<Json<DocumentPage>, Refusal> {
    let (place, member) = service.place(user, [&desk, &scope, &kind], role.as_deref())?;
    let places = member.reads(place)?;
    let after = after.map(|after| parsed("`after`", &after, Key::parse));
    let after = after.transpose()?;
    let page = service.with(move |store| Ok(list_first(store, &places, after.as_ref())?));
    let page = page.await?;
    let entry = |(key, etag): (Key, Etag)| DocumentEntry {
        etag: quoted(&etag),
        key: key.to_string(),
    };
    Ok(Json(DocumentPage {
        documents: page.entries.into_iter().map(entry).collect(),
        next: page.next.map(|key| key.to_string()),
    }))
}

async fn read(
    State(service): Shared,
    user: User,
    Path(path): Path<[String; 4]>,
    Query(Which { role, .. }): Query<Which>,
) -> Result<Response, Refusal> {
    let (place, key, member) = service.document(user, &path, role.as_deref())?;
    let places = member.reads(place)?;
    let answer = service.with(move |store| {
        let stored = read_first(store, &places, &key)?.ok_or(Refusal::NotFound)?;
        let etag = [(header::ETAG, quoted(&stored.etag))];
        Ok((etag, Json(stored.document)).into_response())
    });
    answer.await
}

/// Who sent a write or delete to `path` for `role`, once their token is verified, and the document
/// it names, or why they may not change it.
fn named(
    service: &Service,
    user: Result<User, Refusal>,
    path: &[String; 4],
    role: Option<&str>,
) -> (Asked, Result<(Place, Key), Refusal>) {
    let id = user.as_ref().ok().map(|user| user.id.clone());
    let named = user.and_then(|user| service.document(user, path, role));
    let asked = named.as_ref().ok();
    let asked = Asked {
        user: id,
        document: asked.map(|(place, key, _)| (place.clone(), key.clone())),
    };
    let document = named.and_then(|(place, key, member)| Ok((member.writes(place)?, key)));
    (asked, document)
}

/// Does `work` on the document that `user` names with `path` and `role`, to its end even if the
/// client goes away, and records the `change` it made or was refused. A slow reader of the records holds up the
/// writes and deletes under way, and past [`Limit::QueueDepth`] of them, more are refused.
async fn recorded<T, F>(
    service: Arc<Service>,
    user: Result<User, Refusal>,
    path: [String; 4],
    role: Option<String>,
    change: Change,
    work: impl FnOnce(Arc<Service>, Result<(Place, Key), Refusal>) -> F + Send + 'static,
) -> Result<T, Refusal>
where
    T: Send + 'static,
    F: Future<Output = Result<T, Refusal>> + Send + 'static,
{
    let busy = |_| StoreError::Unavailable("too many writes and deletes are under way".to_owned());
    let permit = Arc::clone(&service.changing)
        .try_acquire_owned()
        .map_err(busy)?;
    let done = tokio::spawn(async move {
        let (asked, document) = named(&service, user, &path, role.as_deref());
        let answer = work(Arc::clone(&service), document).await;
        service
            .records
            .record(asked, change, answer.as_ref().err())
            .await;
        drop(permit);
        answer
    });
    done.await
        .map_err(|error| StoreError::unavailable(&error))?
}

/// The answer to a write: no content, and the document's new `ETag`.
type Written = (StatusCode, [(HeaderName, String); 1]);

async fn write(
    State(service): Shared,
    user: Result<User, Refusal>,
    Path(path): Path<[String; 4]>,
    Query(Which { role, .. }): Query<Which>,
    headers: HeaderMap,
    body: Body,
) -> Result<Written, Refusal> {
    let work = move |service: Arc<Service>, document| async move {
        put_document(&service, document, headers, body).await
    };
    recorded(service, user, path, role, Change::Write, work).await
}

async fn put_document(
    service: &Service,
    document: Result<(Place, Key), Refusal>,
    headers: HeaderMap,
    body: Body,
) -> Result<Written, Refusal> {
    let (place, key) = document?;
    let expected = expected(&headers)?;
    let body = to_bytes(body, Limit::DocumentBytes.max()).await;
    let body = body.map_err(|_| Refusal::TooLong)?;
    let at = place.clone();
    let etag = service.with(move |store| {
        let document = Json::<StateDocument>::from_bytes(&body);
        let Json(document) = document.map_err(|error| Refusal::Body(error.body_text()))?;
        Ok(put(store, &at, &key, &document, &expected)?)
    });
    let etag = quoted(&etag.await?);
    service.listeners.changed(&place);
    Ok((StatusCode::NO_CONTENT, [(header::ETAG, etag)]))
}

async fn remove(
    State(service): Shared,
    user: Result<User, Refusal>,
    Path(path): Path<[String; 4]>,
    Query(Which { role, .. }): Query<Which>,
    headers: HeaderMap,
) -> Result<StatusCode, Refusal> {
    let work = move |service: Arc<Service>, document| async move {
        delete_document(&service, document, headers).await
    };
    recorded(service, user, path, role, Change::Delete, work).await
}

async fn delete_document(
    service: &Service,
    document: Result<(Place, Key), Refusal>,
    headers: HeaderMap,
) -> Result<StatusCode, Refusal> {
    let (place, key) = document?;
    let Expected::Is(etag) = expected(&headers)? else {
        return Err(Refusal::Unconditional);
    };
    let at = place.clone();
    let removed = service.with(move |store| Ok(store.remove(&at, &key, &etag)?));
    removed.await?;
    service.listeners.changed(&place);
    Ok(StatusCode::NO_CONTENT)
}

/// An event for each change to the documents of the user or the team. The stream ends with the token,
/// or when it is too far behind.
async fn events(
    State(service): Shared,
    user: User,
    Path(desk): Path<String>,
) -> Result<impl IntoResponse, Refusal> {
    let ends = Instant::now() + user.lasts.min(STREAM);
    let desk = parsed("the desk", &desk, PlatformId::parse)?;
    let changes = service.listeners.listen(desk, user.key);
    let changes = changes.map_err(Refusal::Streams)?;
    let events = unfold(changes, move |mut changes| async move {
        let change = timeout_at(ends, changes.recv()).await.ok()?.ok()?;
        Some((Event::default().json_data(change), changes))
    });
    Ok(Sse::new(events).keep_alive(KeepAlive::default()))
}

fn quoted(Etag(etag): &Etag) -> String {
    format!("\"{etag}\"")
}

/// What a request says is at its key.
fn expected(headers: &HeaderMap) -> Result<Expected, Refusal> {
    let header = |name| headers.get(name).and_then(|value| value.to_str().ok());
    if header(header::IF_NONE_MATCH) == Some("*") {
        return Ok(Expected::Absent);
    }
    let etag = header(header::IF_MATCH).ok_or(Refusal::Unconditional)?;
    Ok(Expected::Is(Etag(etag.trim_matches('"').into())))
}
