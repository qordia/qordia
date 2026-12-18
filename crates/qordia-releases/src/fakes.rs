//! A [`RuntimeStore`] in memory, for tests in any crate.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use qordia_core::Timestamp;
use qordia_types::policy_v1::UpdateChannel;
use semver::Version;

use crate::{Fact, Facts, Keeper, Kept, RuntimeStore, StoreError};

/// Keeps the copies and the facts in memory, and records each fact at the time it is set to.
#[derive(Debug)]
pub struct MemoryStore {
    inner: Mutex<Inner>,
}

#[derive(Debug)]
struct Inner {
    kept: Vec<Kept>,
    facts: Facts,
    checked: BTreeMap<UpdateChannel, Timestamp>,
    now: Timestamp,
}

impl MemoryStore {
    /// A store that keeps `kept`, and records facts at the epoch until [`Self::set_now`].
    #[must_use]
    pub fn new(kept: Vec<Kept>) -> Self {
        let inner = Inner {
            kept,
            facts: Facts::default(),
            checked: BTreeMap::new(),
            now: Timestamp::EPOCH,
        };
        Self {
            inner: Mutex::new(inner),
        }
    }

    /// Records the facts from now on at `now`.
    pub fn set_now(&self, now: Timestamp) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.now = now;
        }
    }

    /// Keeps a copy of `version` in the user's folder, as a fetch does.
    pub fn keep(&self, version: Version) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.kept.push(Kept {
                version,
                keeper: Keeper::User,
            });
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
        Ok(self.inner()?.kept.clone())
    }

    fn facts(&self, channel: UpdateChannel) -> Result<Facts, StoreError> {
        let inner = self.inner()?;
        let checked = inner.checked.get(&channel).copied();
        Ok(Facts {
            checked,
            ..inner.facts.clone()
        })
    }

    fn record(&self, fact: &Fact) -> Result<(), StoreError> {
        let mut inner = self.inner()?;
        let now = inner.now;
        match fact {
            Fact::Verified(version) => inner.facts.verified.insert(version.clone(), now),
            Fact::Up(version) => inner.facts.up.insert(version.clone(), now),
            Fact::Bad(version) => {
                inner.facts.bad.insert(version.clone());
                None
            }
            Fact::Checked(channel) => inner.checked.insert(*channel, now),
        };
        Ok(())
    }

    fn remove(&self, version: &Version) -> Result<(), StoreError> {
        let mut inner = self.inner()?;
        let theirs = |kept: &Kept| kept.keeper == Keeper::User && kept.version == *version;
        inner.kept.retain(|kept| !theirs(kept));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{at, kept_by, version};

    #[test]
    fn it_records_facts_at_its_time_and_removes_the_users_copy() {
        let one = version("1.0.0");
        let copies = [("1.0.0", Keeper::Installer), ("1.0.0", Keeper::User)];
        let store = MemoryStore::new(kept_by(&copies));
        store.set_now(at(7));
        for fact in [
            Fact::Verified(one.clone()),
            Fact::Up(one.clone()),
            Fact::Bad(one.clone()),
            Fact::Checked(UpdateChannel::Beta),
        ] {
            store.record(&fact).unwrap();
        }
        let facts = store.facts(UpdateChannel::Beta).unwrap();
        assert_eq!(facts.verified.get(&one), Some(&at(7)));
        assert_eq!(facts.up.get(&one), Some(&at(7)));
        assert!(facts.bad.contains(&one));
        assert_eq!(facts.checked, Some(at(7)));
        assert_eq!(store.facts(UpdateChannel::Stable).unwrap().checked, None);
        store.remove(&one).unwrap();
        store.keep(version("2.0.0"));
        let kept = store.kept().unwrap();
        let installers = kept_by(&[("1.0.0", Keeper::Installer), ("2.0.0", Keeper::User)]);
        assert_eq!(kept, installers);
    }
}
