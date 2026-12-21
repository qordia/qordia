//! Which version of the runtime opens a desk, when to fetch another, and when to remove one
//! (docs/adr/0021-releases-and-updates.md). A computer keeps several versions side by side, as each
//! desk may pin one. This crate holds no cryptography: `qordia-policy` verifies a release, and the
//! launcher then records the fact here.
//!
//! Domain crate: pure Rust with no I/O. A [`RuntimeStore`] adapter keeps the runtimes and the facts.
#![forbid(unsafe_code)]

mod choose;
mod facts;
#[cfg(any(test, feature = "fakes"))]
pub mod fakes;
mod store;
mod update;

pub use choose::{Choice, Rules, choose, newest};
pub use facts::{Facts, Keeper, Kept, highest_kept};
pub use store::{Fact, Listing, Release, ReleaseFile, RuntimeStore, StoreError};
pub use update::{
    CHECK_EVERY, channel_file, checks_for_updates, crash_marks_bad, to_remove, to_roll_back,
    update_due, wanted_update,
};

/// What the tests share.
#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use qordia_core::Timestamp;
    use qordia_types::policy_v1::{UpdateChannel, UpdateMode, UpdateRing};
    use semver::{Prerelease, Version};

    use crate::{Keeper, Kept, Rules};

    pub(crate) fn version(raw: &str) -> Version {
        Version::parse(raw).unwrap()
    }

    pub(crate) fn at(millis: u64) -> Timestamp {
        Timestamp::from_millis(millis)
    }

    /// The user's copies of `raws`.
    pub(crate) fn kept(raws: &[&str]) -> Vec<Kept> {
        let copies: Vec<_> = raws.iter().map(|raw| (*raw, Keeper::User)).collect();
        kept_by(&copies)
    }

    pub(crate) fn kept_by(copies: &[(&str, Keeper)]) -> Vec<Kept> {
        let kept = copies.iter().map(|(raw, keeper)| Kept {
            version: version(raw),
            keeper: *keeper,
        });
        kept.collect()
    }

    /// Rules whose policy allows versions below 9.
    pub(crate) fn rules(
        mode: UpdateMode,
        channel: UpdateChannel,
    ) -> Rules<impl Fn(&Version) -> Result<(), String>> {
        let allowed = |version: &Version| match version.major {
            ..9 => Ok(()),
            _ => Err(format!("policy allows Qordia <9, and this is {version}")),
        };
        Rules {
            mode,
            channel,
            ring: UpdateRing::Pilot,
            allowed,
        }
    }

    /// A version of a few, some pre-releases, one of them refused by [`rules`].
    pub(crate) fn any_version() -> impl Strategy<Value = Version> {
        let parts = (
            prop::sample::select(vec![0_u64, 1, 9]),
            0_u64..3,
            any::<bool>(),
        );
        parts.prop_map(|(major, minor, pre)| {
            let mut version = Version::new(major, minor, 0);
            if pre {
                version.pre = Prerelease::new("rc.1").unwrap();
            }
            version
        })
    }

    /// Up to 8 copies, each kept by the user or an installer.
    pub(crate) fn versions() -> impl Strategy<Value = Vec<Kept>> {
        let copy = (any_version(), any::<bool>()).prop_map(|(version, installer)| {
            let keeper = if installer {
                Keeper::Installer
            } else {
                Keeper::User
            };
            Kept { version, keeper }
        });
        prop::collection::vec(copy, 0..8)
    }
}
