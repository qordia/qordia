//! The runtimes a computer keeps, and what its launchers and runtimes recorded of them.

use std::collections::{BTreeMap, BTreeSet};

use qordia_core::Timestamp;
use qordia_types::policy_v1::UpdateChannel;
use semver::Version;

/// Who removes a kept runtime.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keeper {
    /// An installer, and only it.
    Installer,
    /// The launcher's cleanup, from the user's folder.
    User,
}

/// A copy of a version of the runtime kept on this computer, as the CLI keeps one: its folder
/// beside the release's statement and signature.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    /// Its version.
    pub version: Version,
    /// Who removes it.
    pub keeper: Keeper,
}

/// What this user's launchers and runtimes recorded. Each fact is a file of its own, so that two
/// launchers and the updaters of two runtimes record at once and none overwrites another's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// Each version this user verified, kept or removed since, and when last.
    pub verified: BTreeMap<Version, Timestamp>,
    /// Each version whose desk was up, and when last.
    pub up: BTreeMap<Version, Timestamp>,
    /// The versions no longer chosen: one that crashed before it was ever up, one rolled back by
    /// hand, and each one a verified release withdraws.
    pub bad: BTreeSet<Version>,
    /// When a runtime of this user last checked the channel for an update.
    pub checked: Option<Timestamp>,
}

impl Facts {
    /// The highest version on `channel` this user ever verified, which an update must be above.
    pub(crate) fn highest_verified(&self, channel: UpdateChannel) -> Option<&Version> {
        let mut verified = self.verified.keys();
        verified.rfind(|version| on_channel(channel, version))
    }

    /// When `version` was last of use: when its desk was last up or it was last verified, as one
    /// fetched again is new.
    pub(crate) fn last_used(&self, version: &Version) -> Option<Timestamp> {
        let up = self.up.get(version);
        up.max(self.verified.get(version)).copied()
    }
}

/// Whether `version` is on `channel`: stable takes releases only, beta pre-releases too.
pub(crate) fn on_channel(channel: UpdateChannel, version: &Version) -> bool {
    channel == UpdateChannel::Beta || version.pre.is_empty()
}

/// A fact to record. The store records when.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fact {
    /// The version's release was verified, and the runtime kept.
    Verified(Version),
    /// The version is no longer chosen.
    Bad(Version),
    /// A desk on the version was up: the runtime records it.
    Up(Version),
    /// The channel was checked for an update.
    Checked(UpdateChannel),
}

/// Why the store failed.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct StoreError(pub String);

/// Keeps the runtimes, and the facts recorded of them.
pub trait RuntimeStore {
    /// Each copy kept, by an installer or in the user's folder, so a version both keep is listed
    /// twice: at most [`Limit::RuntimeVersions`](qordia_core::Limit::RuntimeVersions) of each.
    ///
    /// # Errors
    ///
    /// When they cannot be listed.
    fn kept(&self) -> Result<Vec<Kept>, StoreError>;

    /// The facts recorded, with when `channel` was last checked: of the versions verified and of
    /// those up, the highest [`Limit::RuntimeVersions`](qordia_core::Limit::RuntimeVersions) of each,
    /// and every version marked bad, as one withdrawn stays refused.
    ///
    /// # Errors
    ///
    /// When they cannot be read, or more versions than that limit are marked bad.
    fn facts(&self, channel: UpdateChannel) -> Result<Facts, StoreError>;

    /// Records `fact` now. Recording a fact again records the time again.
    ///
    /// # Errors
    ///
    /// When it cannot be recorded.
    fn record(&self, fact: &Fact) -> Result<(), StoreError>;

    /// Removes the copy of `version` in the user's folder.
    ///
    /// # Errors
    ///
    /// When it cannot be removed.
    fn remove(&self, version: &Version) -> Result<(), StoreError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{at, version};

    #[test]
    fn the_highest_verified_is_on_the_channel() {
        let mut facts = Facts::default();
        assert_eq!(facts.highest_verified(UpdateChannel::Stable), None);
        for (raw, when) in [("1.0.0", 1), ("1.1.0-rc.1", 2), ("0.9.0", 3)] {
            facts.verified.insert(version(raw), at(when));
        }
        let highest = |channel| facts.highest_verified(channel).map(ToString::to_string);
        assert_eq!(highest(UpdateChannel::Stable).as_deref(), Some("1.0.0"));
        assert_eq!(highest(UpdateChannel::Beta).as_deref(), Some("1.1.0-rc.1"));
    }

    #[test]
    fn a_version_was_last_used_when_last_up_or_verified() {
        let mut facts = Facts::default();
        let one = version("1.0.0");
        assert_eq!(facts.last_used(&one), None);
        facts.verified.insert(one.clone(), at(1));
        assert_eq!(facts.last_used(&one), Some(at(1)));
        facts.up.insert(one.clone(), at(5));
        assert_eq!(facts.last_used(&one), Some(at(5)));
        facts.verified.insert(one.clone(), at(9));
        assert_eq!(facts.last_used(&one), Some(at(9)));
    }
}
