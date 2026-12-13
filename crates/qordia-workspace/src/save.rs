//! The desk's own documents, and the rules for changing one.

use std::sync::Arc;
use std::sync::mpsc::SyncSender;

use qordia_core::{Limit, Timestamp};
use qordia_types::state_v1::StateDocument;
use serde_json::Value;

use crate::key::Key;
use crate::place::{Kind, Place, SyncedKind};
use crate::revision::{next_revision, schema_version};
use crate::store::{Etag, Expected, StateStore, StoreError, Stored};
use crate::sync::{check_queue, entries};

/// How often a change starts over when the sync changes the document meanwhile.
const TRIES: usize = 4;

/// Writes `document` as [`StateStore::write`] does, if a new one still fits in `place`.
///
/// # Errors
///
/// As [`StateStore::write`], and [`StoreError::Limit`] when the place is full.
pub fn put(
    store: &dyn StateStore,
    place: &Place,
    key: &Key,
    document: &StateDocument,
    expected: &Expected,
) -> Result<Etag, StoreError> {
    if *expected == Expected::Absent {
        Limit::DocumentsPerPlace.check(entries(place, store)?.len() + 1)?;
    }
    store.write(place, key, document, expected)
}

/// Changes the document at `key` in `store` with `make`, which gets what is there, and again when
/// another change comes between.
pub(crate) fn change(
    store: &dyn StateStore,
    place: &Place,
    key: &Key,
    mut make: impl FnMut(Option<Stored>) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    for _ in 0..TRIES {
        match make(store.read(place, key)?) {
            Err(StoreError::Stale) => {}
            done => return done,
        }
    }
    Err(StoreError::Stale)
}

/// A new document with `value`, which the desk `by` makes.
pub(crate) fn document(value: Value, by: &str, now: Timestamp) -> StateDocument {
    StateDocument {
        revision: next_revision(None, now, by),
        value,
    }
}

/// Makes `document` the revision after `old`, which it replaces in `place`.
///
/// # Errors
///
/// [`StoreError::Newer`] over a workspace that only a newer runtime can read.
pub(crate) fn revise(
    document: &mut StateDocument,
    place: &Place,
    old: Option<&Stored>,
    by: &str,
    now: Timestamp,
) -> Result<(), StoreError> {
    let old = old.map(|old| &old.document);
    let newer = |old: &StateDocument| schema_version(&old.value) > schema_version(&document.value);
    if place.kind == Kind::Synced(SyncedKind::Workspace) && old.is_some_and(newer) {
        return Err(StoreError::Newer);
    }
    document.revision = next_revision(old.map(|old| &old.revision), now, by);
    Ok(())
}

/// The documents on this computer.
pub struct Documents {
    /// Where they are.
    pub store: Arc<dyn StateStore>,
    /// Names this desk in revisions: a random id.
    pub by: Box<str>,
    /// Hears of each edit that the state service is to have, if there is one.
    pub edited: Option<SyncSender<()>>,
}

impl Documents {
    /// Saves `value` at `key`, over whatever is there.
    ///
    /// # Errors
    ///
    /// [`StoreError::ReadOnly`] for a document of the team, [`StoreError::Newer`] for a workspace that
    /// only a newer runtime can read, [`StoreError::Limit`] when there are too many documents or
    /// unsynced changes, and another [`StoreError`] when the store fails.
    pub fn save(
        &self,
        place: &Place,
        key: &Key,
        value: Value,
        now: Timestamp,
    ) -> Result<(), StoreError> {
        let mut document = document(value, &self.by, now);
        self.change(place, key, |old| {
            revise(&mut document, place, old.as_ref(), &self.by, now)?;
            let expected = Expected::from(old.map(|old| old.etag));
            put(&*self.store, place, key, &document, &expected).map(drop)
        })
    }

    /// Removes the document at `key`, if there is one.
    ///
    /// # Errors
    ///
    /// As [`Self::save`].
    pub fn remove(&self, place: &Place, key: &Key) -> Result<(), StoreError> {
        self.change(place, key, |old| match old {
            Some(old) => self.store.remove(place, key, &old.etag),
            None => Ok(()),
        })
    }

    /// Changes the document at `key` with `make`, which gets what is there.
    fn change(
        &self,
        place: &Place,
        key: &Key,
        mut make: impl FnMut(Option<Stored>) -> Result<(), StoreError>,
    ) -> Result<(), StoreError> {
        place.check_writable()?;
        change(&*self.store, place, key, |old| {
            if self.edited.is_some() {
                check_queue(&*self.store, place, key, old.as_ref().map(|old| &old.etag))?;
            }
            make(old)
        })?;
        self.tell(place);
        Ok(())
    }

    fn tell(&self, place: &Place) {
        if let Some(edited) = &self.edited
            && place.synced().is_some()
        {
            let _waits_already = edited.try_send(());
        }
    }
}
