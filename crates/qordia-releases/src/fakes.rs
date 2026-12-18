//! A [`RuntimeStore`] in memory, for tests in any crate.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use qordia_core::Timestamp;
use qordia_types::policy_v1::UpdateChannel;
use semver::Version;

use crate::{Fact, Facts, Keeper, Kept, Listing, Release, RuntimeStore, StoreError};

/// Keeps the copies and the facts in memory.
#[derive(Debug)]
pub struct MemoryStore {
    inner: Mutex<Inner>,
}

#[derive(Debug)]
struct Inner {
    copies: Vec<(Kept, Option<Release>)>,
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
            inner.copies.push((kept, Some(release)));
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

    fn listing(&self, kept: &Kept) -> Result<Listing, StoreError> {
        let inner = self.inner()?;
        let copy = inner.copies.iter().find(|(copy, _)| copy == kept);
        let release = copy.and_then(|(_, release)| release.as_ref());
        let release = release.ok_or_else(|| StoreError(format!("{kept:?} has no files")))?;
        let measured = |file: &crate::ReleaseFile| (file.path.clone(), file.bytes.len() as u64);
        Ok(Listing {
            statement: release.statement.clone(),
            signature: release.signature.clone(),
            found: release.files.iter().map(measured).collect(),
        })
    }

    fn keep(&self, release: &Release) -> Result<(), StoreError> {
        let mut inner = self.inner()?;
        let kept = Kept {
            version: release.version.clone(),
            keeper: Keeper::User,
        };
        if !inner.copies.iter().any(|(copy, _)| *copy == kept) {
            inner.copies.push((kept, Some(release.clone())));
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ReleaseFile;
    use crate::tests::{at, kept_by, version};

    fn release(raw: &str) -> Release {
        let file = ReleaseFile {
            path: "qordia.exe".to_owned(),
            bytes: b"MZ".to_vec(),
            executable: true,
        };
        Release {
            version: version(raw),
            statement: b"{}".to_vec(),
            signature: b"jws".to_vec(),
            files: vec![file],
        }
    }

    #[test]
    fn it_records_facts_at_their_time() {
        let one = version("1.0.0");
        let store = MemoryStore::new(Vec::new());
        for fact in [
            Fact::Verified(one.clone()),
            Fact::Up(one.clone()),
            Fact::Bad(one.clone()),
            Fact::Checked(UpdateChannel::Beta),
        ] {
            store.record(&fact, at(7)).unwrap();
        }
        let facts = store.facts(UpdateChannel::Beta).unwrap();
        assert_eq!(facts.verified.get(&one), Some(&at(7)));
        assert_eq!(facts.up.get(&one), Some(&at(7)));
        assert!(facts.bad.contains(&one));
        assert_eq!(facts.checked, Some(at(7)));
        assert_eq!(store.facts(UpdateChannel::Stable).unwrap().checked, None);
    }

    #[test]
    fn it_keeps_lists_and_removes_the_users_copies() {
        let store = MemoryStore::new(kept_by(&[("0.9.0", Keeper::User)]));
        store.install(release("1.0.0"));
        store.keep(&release("1.0.0")).unwrap();
        store.keep(&release("1.0.0")).unwrap();
        let both = kept_by(&[
            ("0.9.0", Keeper::User),
            ("1.0.0", Keeper::Installer),
            ("1.0.0", Keeper::User),
        ]);
        assert_eq!(store.kept().unwrap(), both);
        let listing = store.listing(&both[1]).unwrap();
        assert_eq!(listing.found, [("qordia.exe".to_owned(), 2)]);
        assert!(store.listing(&both[0]).is_err());
        store.remove(&version("1.0.0")).unwrap();
        assert_eq!(store.kept().unwrap(), both[..2]);
    }
}
