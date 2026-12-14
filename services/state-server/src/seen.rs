//! When each user last used each desk, for `qordia-storage-server prune`, which works on this
//! service's database too.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use qordia_core::{Clock, Timestamp, lock};
use qordia_types::state_v1::{Revision, StateDocument};
use qordia_workspace::{Expected, Key, Kind, Owner, Place, StateStore, StoreError};
use serde_json::Value;

/// How exactly the service knows when a user was last there.
const DAY: Duration = Duration::from_hours(24);

/// How many users of desks it remembers, so that it reads the database less often.
const USERS: usize = 10_000;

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

    /// Keeps in `store` that the user of `place`, if it is one user's, uses its desk now. A failure
    /// is for the log alone.
    pub(crate) fn note(&self, store: &dyn StateStore, place: Place) {
        let place = Place {
            kind: Kind::Seen,
            ..place
        };
        let now = self.clock.now();
        if !matches!(place.owner, Owner::User(_)) || !self.look(&place, now) {
            return;
        }
        if let Err(error) = self.mark(store, &place, now) {
            lock(&self.looked).remove(&place);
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

    /// Keeps in `place` of `store` that its user was there at `now`, unless it knows so already.
    fn mark(
        &self,
        store: &dyn StateStore,
        place: &Place,
        now: Timestamp,
    ) -> Result<(), StoreError> {
        let key = Key::parse("seen")?;
        let last = store.read(place, &key)?;
        if last.as_ref().and_then(|last| self.seen(&last.document)) > Some(now.saturating_sub(DAY))
        {
            return Ok(());
        }
        let document = StateDocument {
            revision: Revision {
                at: i64::try_from(now.as_millis()).unwrap_or(i64::MAX),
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
    use qordia_workspace::fakes::{MemoryStore, documents, place};
    use qordia_workspace::{PlatformId, SyncedKind};

    use super::*;

    #[test]
    fn a_visit_is_kept_once_a_day() {
        let clock = Arc::new(FakeClock::new(Timestamp::EPOCH.saturating_add(DAY)));
        let store = MemoryStore::new();
        let state = place(&PlatformId::parse("trading").unwrap(), SyncedKind::State);
        let visits = || {
            let seen = Place {
                kind: Kind::Seen,
                ..state.clone()
            };
            let found = documents(&store, &seen).unwrap().into_iter();
            let at = found.map(|(_, document)| document.revision.at);
            at.collect::<Vec<_>>()
        };
        let server = |id: &str| Seen::new(id.to_owned(), Arc::clone(&clock) as Arc<dyn Clock>);
        let [one, other, renamed] = ["a", "a", "b"].map(server);
        let team = Place {
            owner: Owner::Team,
            ..state.clone()
        };
        one.note(&store, team);
        assert!(visits().is_empty(), "nobody came");

        one.note(&store, state.clone());
        let day = 24 * 60 * 60_000;
        assert_eq!(visits(), [day]);
        clock.advance(Duration::from_hours(23));
        one.note(&store, state.clone());
        other.note(&store, state.clone());
        assert_eq!(visits(), [day]);
        renamed.note(&store, state.clone());
        assert_eq!(visits(), [day + day / 24 * 23], "after a backup");
        clock.advance(Duration::from_hours(1));
        one.note(&store, state.clone());
        assert_eq!(visits(), [2 * day]);
    }
}
