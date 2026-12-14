//! When each user last used each desk, for `qordia-storage-server prune`, which works on this
//! service's database too.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use qordia_core::{Clock, Timestamp, lock};
use qordia_types::state_v1::{Revision, StateDocument};
use qordia_workspace::{
    Expected, Key, Kind, Owner, Place, PlatformId, StateStore, StoreError, UserKey,
};
use serde_json::Value;

/// How exactly the service knows when a user was last there.
const DAY: Duration = Duration::from_hours(24);

/// How many users of desks it remembers, so that it reads the database less often.
const USERS: usize = 10_000;

/// When a user used a desk, and the place for that.
pub(crate) struct Visit {
    place: Place,
    at: Timestamp,
}

/// Keeps when each user last used each desk. It writes once a day.
pub(crate) struct Seen {
    /// The name of the documents in the store. A restored backup has old times under another one.
    id: String,
    clock: Arc<dyn Clock>,
    /// When this server last looked, by the place.
    looked: Mutex<BTreeMap<Place, Timestamp>>,
}

impl Seen {
    pub(crate) fn new(id: String, clock: Arc<dyn Clock>) -> Self {
        Self {
            id,
            clock,
            looked: Mutex::default(),
        }
    }

    /// The visit to keep when `user` uses `desk` now, unless this server kept one within a day.
    pub(crate) fn visit(&self, desk: &PlatformId, user: &UserKey) -> Option<Visit> {
        let place = Place {
            desk: desk.clone(),
            owner: Owner::User(user.clone()),
            kind: Kind::Seen,
        };
        let at = self.clock.now();
        self.look(&place, at).then_some(Visit { place, at })
    }

    /// Keeps `visit` in `store`. A failure is for the log alone.
    pub(crate) fn keep(&self, store: &dyn StateStore, visit: &Visit) {
        if let Err(error) = self.mark(store, visit) {
            lock(&self.looked).remove(&visit.place);
            tracing::warn!(%error, "cannot keep when a user was last seen");
        }
    }

    /// Whether the caller should look in the database: of requests at once, one does, once a day.
    fn look(&self, place: &Place, now: Timestamp) -> bool {
        let mut looked = lock(&self.looked);
        let last = looked.get(place);
        if last.is_some_and(|last| now.saturating_since(*last) < DAY) {
            return false;
        }
        if looked.len() >= USERS {
            looked.clear();
        }
        looked.insert(place.clone(), now);
        true
    }

    /// Keeps `visit` in `store`, unless another server has one of the last day.
    fn mark(&self, store: &dyn StateStore, visit: &Visit) -> Result<(), StoreError> {
        let Visit { place, at } = visit;
        let key = Key::parse("seen")?;
        let last = store.read(place, &key)?;
        if last.as_ref().and_then(|last| self.seen(&last.document)) > Some(at.saturating_sub(DAY)) {
            return Ok(());
        }
        let document = StateDocument {
            revision: Revision {
                at: at.as_signed_millis(),
                by: "service".to_owned(),
            },
            value: Value::String(self.id.clone()),
        };
        let expected = Expected::from(last.map(|last| last.etag));
        match store.write(place, &key, &document, &expected) {
            // Another server did.
            Err(StoreError::Stale) => Ok(()),
            done => done.map(|_| ()),
        }
    }

    /// When `document` says that its user was there.
    fn seen(&self, document: &StateDocument) -> Option<Timestamp> {
        let at = u64::try_from(document.revision.at).ok();
        at.filter(|_| document.value == *self.id)
            .map(Timestamp::from_millis)
    }
}

#[cfg(test)]
mod tests {
    use qordia_core::fakes::FakeClock;
    use qordia_workspace::fakes::{MemoryStore, documents};

    use super::*;

    /// What `packages/storage-server/src/retention.test.ts` has too, so `prune` reads what this writes.
    const SEEN: &str = r#"{"revision":{"at":86400000,"by":"service"},"value":"a"}"#;

    #[test]
    fn a_visit_is_kept_once_a_day() {
        let clock = Arc::new(FakeClock::new(Timestamp::EPOCH.saturating_add(DAY)));
        let store = MemoryStore::new();
        let desk = PlatformId::parse("trading").unwrap();
        let alice = UserKey::of("https://login.example", "alice");
        let seen = Place {
            desk: desk.clone(),
            owner: Owner::User(alice.clone()),
            kind: Kind::Seen,
        };
        let kept = || documents(&store, &seen).unwrap();
        let at = || {
            let kept = kept().into_iter();
            kept.map(|(_, document)| document.revision.at)
                .collect::<Vec<_>>()
        };
        let server = |id: &str| Seen::new(id.to_owned(), Arc::clone(&clock) as Arc<dyn Clock>);
        let [one, other, renamed] = ["a", "a", "b"].map(server);
        let visits = |server: &Seen| {
            if let Some(visit) = server.visit(&desk, &alice) {
                server.keep(&store, &visit);
            }
        };
        visits(&one);
        let document = serde_json::from_str(SEEN).unwrap();
        assert_eq!(kept(), [(Key::parse("seen").unwrap(), document)]);
        clock.advance(Duration::from_hours(23));
        visits(&one);
        visits(&other);
        let day = 24 * 60 * 60_000;
        assert_eq!(at(), [day]);
        visits(&renamed);
        assert_eq!(at(), [day + day / 24 * 23], "after a backup");
        clock.advance(Duration::from_hours(1));
        visits(&one);
        assert_eq!(at(), [2 * day]);
    }
}
