//! The team's documents on a state service: those for everyone, and those for one role each.

use std::collections::{BTreeMap, BTreeSet};
use std::iter;

use crate::key::Key;
use crate::place::{Owner, Place};
use crate::store::{Page, StateStore, StoreError, Stored};

/// Who a user is on one desk, as its state service knows them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Member {
    /// The user's roles.
    pub roles: BTreeSet<String>,
    /// If one of those lets them change the team's documents, every role of the desk, whose
    /// documents they may then change too.
    pub manages: Option<BTreeSet<String>>,
}

impl Member {
    /// The places where the user finds the documents of `place`, best first: where two have the
    /// same key, the user sees the first one's.
    ///
    /// # Errors
    ///
    /// [`StoreError::OtherRole`] for the documents of a role that the user may not read.
    pub fn reads(&self, place: Place) -> Result<Vec<Place>, StoreError> {
        match &place.owner {
            Owner::TeamOf(_) => {
                let roles = self
                    .roles
                    .iter()
                    .map(|role| Owner::Role(role.as_str().into()));
                let owners = roles.chain(iter::once(Owner::Team));
                let places = owners.map(|owner| Place {
                    owner,
                    ..place.clone()
                });
                Ok(places.collect())
            }
            Owner::Role(role) if !self.roles.contains(&**role) && !self.manages(role) => {
                Err(StoreError::OtherRole)
            }
            _ => Ok(vec![place]),
        }
    }

    /// The place where the user changes the documents of `place`.
    ///
    /// # Errors
    ///
    /// [`StoreError::ReadOnly`] for the team's, unless the user is an admin, and
    /// [`StoreError::OtherRole`] for those of a role the desk does not grant.
    pub fn writes(&self, place: Place) -> Result<Place, StoreError> {
        match &place.owner {
            Owner::User(_) | Owner::Machine => Ok(place),
            _ if self.manages.is_none() => Err(StoreError::ReadOnly),
            Owner::Role(role) if !self.manages(role) => Err(StoreError::OtherRole),
            Owner::Role(_) | Owner::Team => Ok(place),
            Owner::TeamOf(_) => Ok(Place {
                owner: Owner::Team,
                ..place
            }),
        }
    }

    fn manages(&self, role: &str) -> bool {
        self.manages
            .as_ref()
            .is_some_and(|roles| roles.contains(role))
    }
}

/// The document at `key` in the first of `places` that has one.
///
/// # Errors
///
/// [`StoreError`] when the store cannot be read.
pub fn read_first(
    store: &dyn StateStore,
    places: &[Place],
    key: &Key,
) -> Result<Option<Stored>, StoreError> {
    for place in places {
        if let Some(stored) = store.read(place, key)? {
            return Ok(Some(stored));
        }
    }
    Ok(None)
}

/// The keys after `after` in any of `places`, each with the etag that [`read_first`] finds.
///
/// # Errors
///
/// [`StoreError`] when the store cannot be read.
pub fn list_first(
    store: &dyn StateStore,
    places: &[Place],
    after: Option<&Key>,
) -> Result<Page, StoreError> {
    let mut entries = BTreeMap::new();
    let mut more = None;
    for place in places {
        let page = store.list(place, after)?;
        for (key, etag) in page.entries {
            entries.entry(key).or_insert(etag);
        }
        more = page.next.or(more);
    }
    // A place with more keys gave a full page of those before them, so this page misses none.
    let page = Page::cut(entries.into_iter().collect());
    Ok(Page {
        next: page.next.or(more),
        ..page
    })
}
