//! What the service answers: `docs/admin-service.md`.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use axum::body::{Body, to_bytes};
use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use qordia_adapter_http::{Access, bearer, heartbeats};
use qordia_audit::Fleet;
use qordia_core::{Clock, Limit};
use qordia_manifest::Roles;
use qordia_types::fleet_v1::FleetReport;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tower_http::decompression::RequestDecompressionLayer;
use tower_http::services::ServeDir;

use crate::desks::{Desk, Desks};
use crate::directory::applications;
use crate::refusal::Refusal;

/// How long an installation counts after its last heartbeat.
pub(crate) const KEPT: Duration = Duration::from_hours(30 * 24);

/// The same for one that runs now, which is two heartbeats.
const RUNNING: Duration = Duration::from_mins(30);

/// What the service answers from.
pub(crate) struct Service {
    pub(crate) desks: Desks,
    pub(crate) access: Arc<Access>,
    pub(crate) clock: Arc<dyn Clock>,
    /// The installations, if the service takes heartbeats.
    pub(crate) fleet: Option<Heartbeats>,
}

/// Where heartbeats go.
pub(crate) struct Heartbeats {
    pub(crate) store: Arc<dyn Fleet>,
    /// The token that desks send them with.
    pub(crate) token: String,
}

type Shared = State<Arc<Service>>;

pub(crate) fn router(service: Service) -> Router {
    // Collectors compress what they pass on.
    let metrics = post(metrics).layer(RequestDecompressionLayer::new());
    Router::new()
        .route("/desks/{desk}/v2/apps", get(apps))
        .route("/desks/{desk}/v2/apps/{app}", get(app))
        .route("/desks/{desk}/v1/fleet", get(fleet))
        .route("/desks/{desk}/{*path}", get(file))
        .route("/v1/metrics", metrics)
        .with_state(Arc::new(service))
}

impl Service {
    /// The desk in the folder `name`, once its signature is checked.
    async fn desk(self: &Arc<Self>, name: String) -> Result<Desk, Refusal> {
        let service = Arc::clone(self);
        blocking(move || service.desks.open(&name)).await
    }

    /// The roles that `desk` has, and those of them that the token in `headers` grants.
    async fn roles<'a>(
        &self,
        desk: &'a Desk,
        headers: &HeaderMap,
    ) -> Result<(Option<&'a Roles>, BTreeSet<String>), Refusal> {
        let (_, claims) = self.access.user(headers).await?;
        // The users of a desk that signs in elsewhere are not those of this provider.
        let auth = desk.manifest.auth();
        let auth = auth.filter(|auth| auth.issuer == self.access.issuer());
        let roles = auth.and_then(|auth| auth.roles.as_ref());
        let theirs = roles.and_then(|roles| claims.granted(roles).ok());
        Ok((roles, theirs.unwrap_or_default()))
    }

    /// The apps of the desk in the folder `name`: those for everyone, and with a token, those for
    /// its user's roles.
    async fn apps(
        self: &Arc<Self>,
        name: String,
        headers: &HeaderMap,
    ) -> Result<Vec<Value>, Refusal> {
        let desk = self.desk(name).await?;
        let roles = if headers.contains_key(header::AUTHORIZATION) {
            self.roles(&desk, headers).await?.1
        } else {
            BTreeSet::new()
        };
        let apps = applications(&desk.manifest, &roles);
        apps.map_err(|error| Refusal::Broken(error.to_string()))
    }
}

/// Does `work`, which blocks.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Refusal> + Send + 'static,
) -> Result<T, Refusal> {
    let done = tokio::task::spawn_blocking(work).await;
    done.map_err(|error| Refusal::Broken(error.to_string()))?
}

async fn apps(
    State(service): Shared,
    Path(desk): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, Refusal> {
    let applications = service.apps(desk, &headers).await?;
    Ok(Json(
        json!({ "applications": applications, "message": "OK" }),
    ))
}

async fn app(
    State(service): Shared,
    Path((desk, id)): Path<(String, String)>,
    headers: HeaderMap,
) -> Result<Json<Value>, Refusal> {
    let apps = service.apps(desk, &headers).await?;
    let found = apps.into_iter().find(|app| app["appId"] == id);
    // Whether there is none, or the user may not have it.
    Ok(Json(found.ok_or(Refusal::NotFound)?))
}

/// A file of a desk, such as its manifest, as whoever opens the desk loads it before they sign in.
async fn file(
    State(service): Shared,
    Path((desk, path)): Path<(String, String)>,
    mut request: Request,
) -> Result<Response, Refusal> {
    // On Windows, `GIT~1` may be `.git`.
    let hidden = |part: &str| part.starts_with('.') || (cfg!(windows) && part.contains('~'));
    if path.split(['/', '\\']).any(hidden) {
        return Err(Refusal::NotFound);
    }
    let desk = service.desk(desk).await?;
    // Below `/desks/<desk>`, still as the client wrote it. A folder is its page, as it is on a desk
    // that has the files itself.
    let below = request.uri().path().splitn(4, '/').nth(3);
    let page = if path.ends_with('/') {
        "index.html"
    } else {
        ""
    };
    let below = below.and_then(|below| format!("/{below}{page}").parse::<Uri>().ok());
    *request.uri_mut() = below.ok_or(Refusal::NotFound)?;
    let mut files = ServeDir::new(desk.folder).append_index_html_on_directories(false);
    let answer = files.try_call(request).await;
    let answer = answer.map_err(|error| Refusal::Broken(error.to_string()))?;
    if answer.status() == StatusCode::NOT_FOUND {
        return Err(Refusal::NotFound);
    }
    Ok(answer.map(Body::new))
}

/// What the installations of a desk run, for its admins.
async fn fleet(
    State(service): Shared,
    Path(desk): Path<String>,
    headers: HeaderMap,
) -> Result<Json<FleetReport>, Refusal> {
    let desk = service.desk(desk).await?;
    let (roles, theirs) = service.roles(&desk, &headers).await?;
    if roles.is_none_or(|roles| roles.admins.is_disjoint(&theirs)) {
        return Err(Refusal::NotAdmin);
    }
    let store = service.fleet.as_ref().ok_or(Refusal::NotFound)?;
    let (store, now) = (Arc::clone(&store.store), service.clock.now());
    let desk = desk.manifest.desk_id().to_owned();
    let report = blocking(move || {
        let (since, lately) = (now.saturating_sub(KEPT), now.saturating_sub(RUNNING));
        let groups = store.groups(&desk, since, lately)?;
        Ok(FleetReport { desk, groups })
    });
    Ok(Json(report.await?))
}

/// Keeps the heartbeats in an OTLP request, and no other metric.
async fn metrics(
    State(service): Shared,
    headers: HeaderMap,
    body: Body,
) -> Result<impl IntoResponse, Refusal> {
    let fleet = service.fleet.as_ref().ok_or(Refusal::NotFound)?;
    // Hashes, so how long they take to compare tells nothing of the token.
    let hash = |token: &str| Sha256::digest(token);
    if bearer(&headers).map(hash) != Some(hash(&fleet.token)) {
        return Err(Refusal::NoIngestToken);
    }
    let body = to_bytes(body, Limit::MetricsBytes.max()).await;
    let body = body.map_err(|_| Refusal::TooLong)?;
    let heard = heartbeats(&body).map_err(|error| Refusal::Body(error.to_string()))?;
    if !heard.is_empty() {
        let (store, now) = (Arc::clone(&fleet.store), service.clock.now());
        blocking(move || Ok(store.keep(&heard, now)?)).await?;
    }
    // An empty `ExportMetricsServiceResponse`: all of it arrived.
    Ok([(header::CONTENT_TYPE, "application/x-protobuf")])
}
