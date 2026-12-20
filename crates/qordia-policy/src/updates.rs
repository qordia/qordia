//! Which versions of Qordia may run, which are fetched for the user, and from where (ADR 0021).

pub use qordia_types::policy_v1::{UpdateChannel, UpdateMode, UpdateRing};
use semver::VersionReq;
use url::Url;

use crate::Policies;
use crate::prefix::Prefix;
use crate::reader::{Reader, entry};

/// The versions of Qordia a level allows.
#[derive(Clone, Debug)]
pub(crate) enum Versions {
    Range(VersionReq),
    /// The setting cannot be read, so it allows none.
    Unreadable,
}

/// `UpdateMirrorUrl`, as the computer's policy sets it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Mirror {
    /// The folder it names.
    At(Url),
    /// The setting cannot be read, so nothing is fetched.
    Unreadable,
}

/// What one level sets of the versions of Qordia that run and that it fetches.
#[derive(Clone, Debug)]
pub(crate) struct Runtimes {
    /// `AllowedRuntimeVersions`.
    pub(crate) allowed: Option<Versions>,
    pub(crate) mode: Option<UpdateMode>,
    pub(crate) channel: Option<UpdateChannel>,
    pub(crate) ring: Option<UpdateRing>,
    pub(crate) mirror: Option<Mirror>,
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
            ring: reader.choice("UpdateRing", (UpdateRing::Broad, "broad"), "pilot or broad"),
            mirror: mirror(reader),
        }
    }
}

/// `UpdateMirrorUrl`: a folder, whether or not its URL ends in `/`, as every place of releases is.
fn mirror(reader: &mut Reader<'_>) -> Option<Mirror> {
    let key = "UpdateMirrorUrl";
    let raw = reader.get(key)?;
    match entry(raw).and_then(Prefix::parse) {
        Ok(prefix) => Some(Mirror::At(prefix.into_url())),
        Err(why) => {
            let fix = "give the URL of a folder, such as https://qordia-mirror.acme.example/";
            reader.issue(key, format!("{why}, so no version is fetched"), fix);
            Some(Mirror::Unreadable)
        }
    }
}

impl Policies {
    /// `UpdateMode`: the lowest any level sets, in the order off, managed, self, or else `unset`,
    /// which the launcher gives as managed where it was installed for the whole computer. Off
    /// when `UpdateMirrorUrl` cannot be read, so that nothing is fetched from elsewhere.
    #[must_use]
    pub fn update_mode(&self, unset: UpdateMode) -> UpdateMode {
        if self.mirror() == Some(&Mirror::Unreadable) {
            return UpdateMode::Off;
        }
        let set = self.levels.iter().filter_map(|s| s.runtimes.mode);
        set.min().unwrap_or(unset)
    }

    /// `UpdateChannel`: beta only if every level that sets it says so. Not set: stable.
    #[must_use]
    pub fn update_channel(&self) -> UpdateChannel {
        let set = self.levels.iter().filter_map(|s| s.runtimes.channel);
        set.min().unwrap_or(UpdateChannel::Stable)
    }

    /// `UpdateRing`: pilot only if every level that sets it says so. Not set: pilot.
    #[must_use]
    pub fn update_ring(&self) -> UpdateRing {
        let set = self.levels.iter().filter_map(|s| s.runtimes.ring);
        set.min().unwrap_or(UpdateRing::Pilot)
    }

    /// The folder `UpdateMirrorUrl` names, which only the computer's policy sets, if it can be
    /// read. `None`: Qordia's own places.
    #[must_use]
    pub fn update_mirror(&self) -> Option<&Url> {
        match self.mirror()? {
            Mirror::At(url) => Some(url),
            Mirror::Unreadable => None,
        }
    }

    fn mirror(&self) -> Option<&Mirror> {
        self.levels.iter().find_map(|s| s.runtimes.mirror.as_ref())
    }
}
