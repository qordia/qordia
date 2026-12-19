//! Which versions of Qordia may run, which are fetched for the user, and from where (ADR 0021).

pub use qordia_types::policy_v1::{UpdateChannel, UpdateMode};
use semver::VersionReq;

use crate::Policies;
use crate::reader::Reader;

/// The versions of Qordia a level allows.
#[derive(Clone, Debug)]
pub(crate) enum Versions {
    Range(VersionReq),
    /// The setting cannot be read, so it allows none.
    Unreadable,
}

/// What one level sets of the versions of Qordia that run and that it fetches.
#[derive(Clone, Debug)]
pub(crate) struct Runtimes {
    /// `AllowedRuntimeVersions`.
    pub(crate) allowed: Option<Versions>,
    pub(crate) mode: Option<UpdateMode>,
    pub(crate) channel: Option<UpdateChannel>,
}

impl Runtimes {
    pub(crate) fn read(reader: &mut Reader<'_>) -> Self {
        Self {
            allowed: reader.versions(),
            mode: reader.choice(
                "UpdateMode",
                (UpdateMode::Off, "off"),
                "off, managed or self",
            ),
            channel: reader.choice(
                "UpdateChannel",
                (UpdateChannel::Stable, "stable"),
                "stable or beta",
            ),
        }
    }
}

impl Policies {
    /// `UpdateMode`: the lowest any level sets, in the order off, managed, self, or else `unset`,
    /// which the launcher gives as managed where it was installed for the whole computer.
    #[must_use]
    pub fn update_mode(&self, unset: UpdateMode) -> UpdateMode {
        let set = self.levels.iter().filter_map(|s| s.runtimes.mode);
        set.min().unwrap_or(unset)
    }

    /// `UpdateChannel`: beta only if every level that sets it says so. Not set: stable.
    #[must_use]
    pub fn update_channel(&self) -> UpdateChannel {
        let set = self.levels.iter().filter_map(|s| s.runtimes.channel);
        set.min().unwrap_or(UpdateChannel::Stable)
    }
}
