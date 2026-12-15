//! A state service in memory, for desks of tests.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender};
use std::sync::{Arc, Mutex};

use qordia_auth::AccessToken;
use qordia_core::lock;
use qordia_runtime::StateService;
use qordia_types::state_v1::{Capabilities, StateDocument};
use qordia_workspace::fakes::MemoryStore;
use qordia_workspace::{
    Etag, Expected, Key, Member, Owner, Page, Place, PlatformId, StateStore, StoreError, Stored,
    UserKey, list_first, read_first,
};

use crate::support::ISSUER;

/// A state service in memory, which checks that a token only reaches the documents of its user.
#[derive(Clone, Default)]
pub(crate) struct Service(pub(crate) Arc<Inner>);

#[derive(Default)]
pub(crate) struct Inner {
    pub(crate) documents: MemoryStore,
    down: AtomicBool,
    /// Whether it goes down at the next write.
    failing: AtomicBool,
    /// Whether another computer changes a document just before the next write of it.
    raced: AtomicBool,
    /// How many writes it was asked for.
    writes: AtomicUsize,
    /// Whether it knows nobody's roles.
    without_roles: AtomicBool,
    /// The roles of those who have any.
    members: Mutex<BTreeMap<UserKey, Member>>,
    /// Whether it refuses everyone the team's documents.
    pub(crate) private: AtomicBool,
    pub(crate) watching: Mutex<Option<SyncSender<()>>>,
    /// What the next sync waits for once it has its token.
    pub(crate) gate: Mutex<Option<Receiver<()>>>,
}

/// The service for the user with this token.
struct Store(Arc<Inner>, AccessToken);

impl StateService for Service {
    fn open(&self, token: AccessToken) -> Result<(Box<dyn StateStore>, Capabilities), StoreError> {
        let gate = lock(&self.0.gate).take();
        if let Some(gate) = gate {
            gate.recv().unwrap();
        }
        if self.0.down.load(Ordering::SeqCst) {
            return Err(StoreError::Unavailable("down".to_owned()));
        }
        let about = Capabilities {
            id: "fake".to_owned(),
            live: true,
            team_roles: Some(!self.0.without_roles.load(Ordering::SeqCst)),
        };
        Ok((Box::new(Store(self.0.clone(), token)), about))
    }

    fn watch(&self, _desk: &PlatformId, _token: &AccessToken, changed: SyncSender<()>) {
        *lock(&self.0.watching) = Some(changed);
    }

    fn stop(&self) {
        *lock(&self.0.watching) = None;
    }
}

impl Store {
    /// Who the token's user is, once they may ask for `place`.
    fn member(&self, place: &Place) -> Member {
        let (user, _) = self.1.expose().split_once('\'').unwrap();
        let user = UserKey::of(ISSUER, user);
        let theirs = match &place.owner {
            Owner::User(owner) | Owner::TeamOf(owner) => *owner == user,
            Owner::Team | Owner::Role(_) => true,
            Owner::Machine => false,
        };
        assert!(theirs, "{place}");
        assert!(
            place.synced().is_some(),
            "{place} never leaves the computer"
        );
        let members = lock(&self.0.members);
        members.get(&user).cloned().unwrap_or_default()
    }
}

impl StateStore for Store {
    fn read(&self, place: &Place, key: &Key) -> Result<Option<Stored>, StoreError> {
        let places = self.member(place).reads(place.clone())?;
        read_first(&self.0.documents, &places, key)
    }

    fn write(
        &self,
        place: &Place,
        key: &Key,
        document: &StateDocument,
        expected: &Expected,
    ) -> Result<Etag, StoreError> {
        self.0.writes.fetch_add(1, Ordering::SeqCst);
        if self.0.failing.swap(false, Ordering::SeqCst) {
            self.0.down.store(true, Ordering::SeqCst);
            return Err(StoreError::Unavailable("down".to_owned()));
        }
        if self.0.raced.swap(false, Ordering::SeqCst) {
            return Err(StoreError::Stale);
        }
        if let Some(changed) = &*lock(&self.0.watching) {
            let _waits_already = changed.try_send(());
        }
        let place = self.member(place).writes(place.clone())?;
        self.0.documents.write(&place, key, document, expected)
    }

    fn remove(&self, place: &Place, key: &Key, expected: &Etag) -> Result<(), StoreError> {
        let place = self.member(place).writes(place.clone())?;
        self.0.documents.remove(&place, key, expected)
    }

    fn list(&self, place: &Place, after: Option<&Key>) -> Result<Page, StoreError> {
        if matches!(place.owner, Owner::TeamOf(_)) && self.0.private.load(Ordering::SeqCst) {
            return Err(StoreError::Denied("not yours".to_owned()));
        }
        let places = self.member(place).reads(place.clone())?;
        list_first(&self.0.documents, &places, after)
    }
}

impl Service {
    /// Gives `user` the roles of `member`.
    pub(crate) fn admit(&self, user: &str, member: Member) {
        lock(&self.0.members).insert(UserKey::of(ISSUER, user), member);
    }

    /// Has it know nobody's roles.
    pub(crate) fn forget_roles(&self) {
        self.0.without_roles.store(true, Ordering::SeqCst);
    }

    /// Whether nobody can reach it.
    pub(crate) fn set_down(&self, down: bool) {
        self.0.down.store(down, Ordering::SeqCst);
    }

    /// Has it go down at the next write.
    pub(crate) fn fail_at_write(&self) {
        self.0.failing.store(true, Ordering::SeqCst);
    }

    /// Has another computer change a document just before the next write of it.
    pub(crate) fn race(&self) {
        self.0.raced.store(true, Ordering::SeqCst);
    }

    /// How many writes it was asked for.
    pub(crate) fn writes(&self) -> usize {
        self.0.writes.load(Ordering::SeqCst)
    }
}
