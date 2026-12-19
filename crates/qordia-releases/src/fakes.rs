//! A [`RuntimeStore`] in memory, for tests in any crate.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use qordia_core::{Limit, Timestamp};
use qordia_types::policy_v1::UpdateChannel;
use semver::Version;

use crate::{Fact, Facts, Keeper, Kept, Listing, Release, ReleaseFile, RuntimeStore, StoreError};

/// Keeps the copies and the facts in memory.
#[derive(Debug)]
pub struct MemoryStore {
    inner: Mutex<Inner>,
}

/// Each copy holds nothing that can be read, why it is not whole, or its release.
type Holds = Option<Result<Release, String>>;

#[derive(Debug)]
struct Inner {
    copies: Vec<(Kept, Holds)>,
    facts: Facts,
    checked: BTreeMap<UpdateChannel, Timestamp>,
}

impl MemoryStore {
    /// A store that keeps `kept`, with no files.
    #[must_use]
    pub fn new(kept: Vec<Kept>) -> Self {
        let inner = Inner {
            copies: kept.into_iter().map(|kept| (kept, None)).collect(),
            facts: Facts::default(),
            checked: BTreeMap::new(),
        };
        Self {
            inner: Mutex::new(inner),
        }
    }

    /// Keeps `release` as an installer does.
    pub fn install(&self, release: Release) {
        if let Ok(mut inner) = self.inner.lock() {
            let kept = Kept {
                version: release.version.clone(),
                keeper: Keeper::Installer,
            };
            inner.copies.push((kept, Some(Ok(release))));
        }
    }

    /// Has the copy `kept` be not whole, for `why`.
    pub fn break_copy(&self, kept: &Kept, why: &str) {
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        let copies = inner.copies.iter_mut().filter(|(copy, _)| copy == kept);
        for (_, holds) in copies {
            *holds = Some(Err(why.to_owned()));
        }
    }

    fn inner(&self) -> Result<MutexGuard<'_, Inner>, StoreError> {
        self.inner
            .lock()
            .map_err(|_| StoreError("the store's lock is poisoned".to_owned()))
    }
}

impl RuntimeStore for MemoryStore {
    fn kept(&self) -> Result<Vec<Kept>, StoreError> {
        Ok(self
            .inner()?
            .copies
            .iter()
            .map(|(kept, _)| kept.clone())
            .collect())
    }

    fn facts(&self, channel: UpdateChannel) -> Result<Facts, StoreError> {
        let inner = self.inner()?;
        let checked = inner.checked.get(&channel).copied();
        Ok(Facts {
            checked,
            ..inner.facts.clone()
        })
    }

    fn listing(&self, kept: &Kept) -> Result<Result<Listing, String>, StoreError> {
        let inner = self.inner()?;
        let copy = inner.copies.iter().find(|(copy, _)| copy == kept);
        let holds = copy.and_then(|(_, holds)| holds.as_ref());
        let holds = holds.ok_or_else(|| StoreError(format!("{kept:?} has no files")))?;
        Ok(holds.as_ref().map(listing_of).map_err(Clone::clone))
    }

    fn keep(&self, release: &Release) -> Result<(), StoreError> {
        let mut inner = self.inner()?;
        let kept = Kept {
            version: release.version.clone(),
            keeper: Keeper::User,
        };
        if !inner.copies.iter().any(|(copy, _)| *copy == kept) {
            inner.copies.push((kept, Some(Ok(release.clone()))));
        }
        Ok(())
    }

    fn record(&self, fact: &Fact, at: Timestamp) -> Result<(), StoreError> {
        let mut inner = self.inner()?;
        match fact {
            Fact::Verified(version) => inner.facts.verified.insert(version.clone(), at),
            Fact::Up(version) => inner.facts.up.insert(version.clone(), at),
            Fact::Bad(version) => {
                inner.facts.bad.insert(version.clone());
                None
            }
            Fact::Checked(channel) => inner.checked.insert(*channel, at),
        };
        Ok(())
    }

    fn remove(&self, version: &Version) -> Result<(), StoreError> {
        let mut inner = self.inner()?;
        let theirs = |kept: &Kept| kept.keeper == Keeper::User && kept.version == *version;
        inner.copies.retain(|(kept, _)| !theirs(kept));
        Ok(())
    }
}

/// A release of `version` to keep, shaped as an app of macOS: a program and a file, each in a
/// folder. The store checks nothing it holds.
#[must_use]
pub fn release(version: Version) -> Release {
    let file = |path: &str, bytes: &[u8], executable| ReleaseFile {
        path: path.to_owned(),
        bytes: bytes.to_vec(),
        executable,
    };
    Release {
        statement: format!(r#"{{"version":"{version}"}}"#).into_bytes(),
        version,
        signature: b"jws".to_vec(),
        files: vec![
            file("Qordia.app/Contents/MacOS/qordia-shell", b"MZ", true),
            file("Qordia.app/Contents/Info.plist", b"<plist/>", false),
        ],
    }
}

/// What a copy of `release` holds, its files by path.
fn listing_of(release: &Release) -> Listing {
    let measured = |file: &ReleaseFile| (file.path.clone(), file.bytes.len() as u64);
    let mut found: Vec<(String, u64)> = release.files.iter().map(measured).collect();
    found.sort();
    Listing {
        statement: release.statement.clone(),
        signature: release.signature.clone(),
        found,
    }
}

/// Every test a store must pass, on one whose installer keeps `installed`, a version below
/// 1.0.0, and whose user has kept and recorded nothing.
///
/// # Errors
///
/// When the store fails where it should not.
///
/// # Panics
///
/// When the store does not do what [`RuntimeStore`] asks.
pub fn check_store(store: &dyn RuntimeStore, installed: &Release) -> Result<(), StoreError> {
    let theirs = Kept {
        version: installed.version.clone(),
        keeper: Keeper::Installer,
    };
    let only_theirs = std::slice::from_ref(&theirs);
    assert_eq!(store.kept()?, only_theirs, "the installer's copy");
    assert_eq!(
        listed(store, &theirs)?,
        listing_of(installed),
        "what it holds"
    );
    check_copies(store, installed)?;
    assert_eq!(
        store.kept()?,
        only_theirs,
        "only the installer's copy is left"
    );
    check_facts(store)
}

/// What the copy `kept`, which is whole, holds, its files by path.
fn listed(store: &dyn RuntimeStore, kept: &Kept) -> Result<Listing, StoreError> {
    let not_whole = |why| StoreError(format!("{kept:?} is whole, yet {why}"));
    let mut listing = store.listing(kept)?.map_err(not_whole)?;
    listing.found.sort();
    Ok(listing)
}

fn check_copies(store: &dyn RuntimeStore, installed: &Release) -> Result<(), StoreError> {
    let mine = release(Version::new(1, 0, 0));
    let kept = Kept {
        version: mine.version.clone(),
        keeper: Keeper::User,
    };
    store.keep(&mine)?;
    store.keep(&Release {
        statement: b"another".to_vec(),
        ..mine.clone()
    })?;
    let first = listing_of(&mine);
    assert_eq!(listed(store, &kept)?, first, "the copy kept first");
    store.keep(installed)?;
    assert_eq!(
        store.kept()?.len(),
        3,
        "a version both keep is listed twice"
    );
    for version in [&installed.version, &mine.version, &mine.version] {
        store.remove(version)?;
    }
    Ok(())
}

fn check_facts(store: &dyn RuntimeStore) -> Result<(), StoreError> {
    let (stable, one) = (UpdateChannel::Stable, Version::new(1, 0, 0));
    assert_eq!(store.facts(stable)?, Facts::default(), "nothing recorded");
    let (first, then) = (Timestamp::from_millis(1), Timestamp::from_millis(2));
    for fact in [
        Fact::Verified(one.clone()),
        Fact::Up(one.clone()),
        Fact::Checked(stable),
    ] {
        store.record(&fact, first)?;
        store.record(&fact, then)?;
    }
    let facts = store.facts(stable)?;
    assert_eq!(
        (facts.verified.get(&one), facts.up.get(&one)),
        (Some(&then), Some(&then))
    );
    assert_eq!(facts.checked, Some(then), "when it was last checked");
    assert_eq!(
        store.facts(UpdateChannel::Beta)?.checked,
        None,
        "each channel apart"
    );
    // Two past the most, so a store that forgets the lowest is counted as one that does not.
    let most = u64::try_from(Limit::RuntimeVersions.max()).unwrap_or(u64::MAX);
    for patch in 0..=most.saturating_add(1) {
        store.record(&Fact::Bad(Version::new(0, 0, patch)), first)?;
    }
    let facts = store.facts(stable)?.capped();
    let lowest = Version::new(0, 0, 2);
    assert_eq!(facts.bad.first(), Some(&lowest), "the highest marked bad");
    assert_eq!(facts.bad_below, Some(lowest), "below them all are bad");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_passes_the_store_contract() {
        let store = MemoryStore::new(Vec::new());
        let installed = release(Version::new(0, 9, 0));
        store.install(installed.clone());
        check_store(&store, &installed).unwrap();
    }

    #[test]
    fn a_copy_with_no_files_cannot_be_read() {
        let kept = Kept {
            version: Version::new(1, 0, 0),
            keeper: Keeper::User,
        };
        let store = MemoryStore::new(vec![kept.clone()]);
        assert!(store.listing(&kept).is_err());
    }
}
