//! The team's workspaces on the state service, which decides who may change them.

use qordia_core::Timestamp;
use qordia_types::workspace_v1::WorkspaceSnapshot;

use crate::key::Key;
use crate::layouts::value;
use crate::place::{Kind, Owner, Place, PlatformId, SyncedKind};
use crate::save::{change, document, revise};
use crate::store::{Expected, StateStore, StoreError};

/// A workspace of a desk's team.
#[derive(Clone, Copy, Debug)]
pub struct TeamWorkspace<'a> {
    /// The desk.
    pub desk: &'a PlatformId,
    /// The role whose users it is for, or none for everyone.
    pub role: Option<&'a str>,
    /// Its name.
    pub name: &'a Key,
}

impl TeamWorkspace<'_> {
    /// Puts `snapshot` there, over any that is, on the state service `there`. `by` names the desk.
    ///
    /// # Errors
    ///
    /// [`StoreError::Denied`] when the user may not, [`StoreError::Newer`] over one that only a newer
    /// runtime can read, and another [`StoreError`] when the service fails.
    pub fn publish(
        &self,
        there: &dyn StateStore,
        snapshot: WorkspaceSnapshot,
        by: &str,
        now: Timestamp,
    ) -> Result<(), StoreError> {
        let place = self.place();
        let mut document = document(value(snapshot)?, by, now);
        change(there, &place, self.name, |old| {
            revise(&mut document, &place, old.as_ref(), by, now)?;
            let expected = Expected::from(old.map(|old| old.etag));
            there
                .write(&place, self.name, &document, &expected)
                .map(drop)
        })
    }

    /// Takes it back from the state service `there`, if it is there.
    ///
    /// # Errors
    ///
    /// [`StoreError::Denied`] when the user may not, and another when the service fails.
    pub fn unpublish(&self, there: &dyn StateStore) -> Result<(), StoreError> {
        let place = self.place();
        change(there, &place, self.name, |old| match old {
            Some(old) => there.remove(&place, self.name, &old.etag),
            None => Ok(()),
        })
    }

    fn place(&self) -> Place {
        Place {
            desk: self.desk.clone(),
            owner: self
                .role
                .map_or(Owner::Team, |role| Owner::Role(role.into())),
            kind: Kind::Synced(SyncedKind::Workspace),
        }
    }
}
