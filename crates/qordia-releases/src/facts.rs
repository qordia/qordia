//! The runtimes a computer keeps, and what its launchers and runtimes recorded of them.

use std::collections::{BTreeMap, BTreeSet};

use qordia_core::{Limit, Timestamp};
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
    /// Below this version every one counts as bad: the lowest of `bad`, when more are marked bad
    /// than the store gives.
    pub bad_below: Option<Version>,
    /// When a runtime of this user last checked the channel for an update.
    pub checked: Option<Timestamp>,
}

impl Facts {
    /// The facts as the launcher counts them: the highest [`Limit::RuntimeVersions`] versions of
    /// each kind and, past that many marked bad, the lowest of those as [`Facts::bad_below`] too,
    /// as a version withdrawn stays refused. So a store may forget all but the highest one more
    /// than that of each kind.
    #[must_use]
    pub fn capped(self) -> Self {
        let most = Limit::RuntimeVersions.max();
        let over = self.bad.len() > most;
        let bad: BTreeSet<Version> = self.bad.into_iter().rev().take(most).collect();
        let below = bad.first().filter(|_| over).cloned();
        Self {
            verified: self.verified.into_iter().rev().take(most).collect(),
            up: self.up.into_iter().rev().take(most).collect(),
            bad_below: self.bad_below.max(below),
            bad,
            checked: self.checked,
        }
    }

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

/// The copies `kept` as the launcher counts them: the highest [`Limit::RuntimeVersions`] of each
/// keeper's, newest first.
#[must_use]
pub fn highest_kept(mut kept: Vec<Kept>) -> Vec<Kept> {
    let most = Limit::RuntimeVersions.max();
    kept.sort_by(|one, other| other.version.cmp(&one.version));
    let (mut installer, mut user) = (0_usize, 0_usize);
    kept.retain(|copy| {
        let count = match copy.keeper {
            Keeper::Installer => &mut installer,
            Keeper::User => &mut user,
        };
        *count = count.saturating_add(1);
        *count <= most
    });
    kept
}

/// Whether `version` is on `channel`: stable takes releases only, beta pre-releases too.
pub(crate) fn on_channel(channel: UpdateChannel, version: &Version) -> bool {
    channel == UpdateChannel::Beta || version.pre.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{at, kept_by, version};

    #[test]
    fn past_the_most_marked_bad_every_version_below_counts_as_bad() {
        let most = u64::try_from(Limit::RuntimeVersions.max()).unwrap();
        let bad = (0..=most).map(|patch| Version::new(0, 0, patch)).collect();
        let facts = Facts {
            bad,
            ..Facts::default()
        }
        .capped();
        assert_eq!(facts.bad.len(), Limit::RuntimeVersions.max());
        assert_eq!(facts.bad_below, Some(Version::new(0, 0, 1)));
        assert_eq!(facts.clone().capped(), facts, "counted once or twice alike");
    }

    #[test]
    fn the_highest_copies_of_each_keeper_count() {
        let most = u64::try_from(Limit::RuntimeVersions.max()).unwrap();
        let mut kept = kept_by(&[("9.0.0", Keeper::Installer)]);
        kept.extend((0..=most).map(|patch| Kept {
            version: Version::new(1, 0, patch),
            keeper: Keeper::User,
        }));
        let counted = highest_kept(kept);
        assert_eq!(counted.len(), Limit::RuntimeVersions.max() + 1);
        assert_eq!(counted[0].version, version("9.0.0"));
        assert!(
            !counted
                .iter()
                .any(|copy| copy.version == Version::new(1, 0, 0))
        );
    }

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
