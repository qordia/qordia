//! Where Qordia's releases are published, and the keys that sign them: built in, or in a debug
//! build, what the environment names for tests.

use qordia_core::Clock;
use qordia_policy::RUNTIME_PLATFORM;
use qordia_runtime::{Fetch, Releases, Runtimes};
use url::Url;

use crate::FolderStore;

/// The keys that sign releases, as a JSON Web Key Set, which the CLI trusts too.
const KEYS: &str = include_str!("../../../packages/cli/runtime-keys.json");

/// Where releases are, each in `v<version>/`, as the CLI finds them too.
const RELEASES: &str = "https://github.com/qordia/qordia/releases/download/";

/// Where the channels' files are, each `<channel>.json`.
const CHANNELS: &str = "https://qordia.app/releases/";

/// Where releases are published, and the keys that sign them.
#[derive(Clone, Debug)]
pub struct Published {
    /// The keys that sign releases, as a JSON Web Key Set.
    pub keys: String,
    /// Where releases are, each in `v<version>/`.
    pub releases: Url,
    /// Where the channels' files are, each `<channel>.json`.
    pub channels: Url,
}

impl Published {
    /// Qordia's. In a debug build, for tests, `QORDIA_TEST_RELEASE_KEYS` may give other keys,
    /// `QORDIA_RUNTIME_MIRROR` another place for releases, as for the CLI, and
    /// `QORDIA_TEST_CHANNELS` another for the channels' files.
    ///
    /// # Errors
    ///
    /// When a place the environment names is not a URL.
    pub fn qordia() -> Result<Self, String> {
        let place = |name: &str, built_in: &str| {
            let mut raw = test_value(name).unwrap_or_else(|| built_in.to_owned());
            if !raw.ends_with('/') {
                raw.push('/');
            }
            Url::parse(&raw).map_err(|error| format!("{raw}: {error}"))
        };
        Ok(Self {
            keys: test_value("QORDIA_TEST_RELEASE_KEYS").unwrap_or_else(|| KEYS.to_owned()),
            releases: place("QORDIA_RUNTIME_MIRROR", RELEASES)?,
            channels: place("QORDIA_TEST_CHANNELS", CHANNELS)?,
        })
    }

    /// The runtimes `store` keeps, checked against these keys for this computer's platform, with
    /// `clock` giving the time each fact is recorded at.
    #[must_use]
    pub fn runtimes<'a>(
        &'a self,
        store: &'a FolderStore,
        clock: &'a dyn Clock,
    ) -> Runtimes<'a, FolderStore> {
        Runtimes {
            store,
            clock,
            keys: &self.keys,
            platform: RUNTIME_PLATFORM,
        }
    }

    /// The runtimes `store` keeps, as [`Self::runtimes`], and these places, which `fetch` reads.
    #[must_use]
    pub fn releases<'a, F: Fetch>(
        &'a self,
        store: &'a FolderStore,
        clock: &'a dyn Clock,
        fetch: &'a F,
    ) -> Releases<'a, FolderStore, F> {
        Releases {
            runtimes: self.runtimes(store, clock),
            fetch,
            releases: &self.releases,
            channels: &self.channels,
        }
    }
}

/// The value of the environment variable `name`, in a debug build.
pub(crate) fn test_value(name: &str) -> Option<String> {
    if cfg!(debug_assertions) {
        std::env::var(name).ok()
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qordias_places_and_keys_can_be_read() {
        let published = Published::qordia().unwrap();
        assert_eq!(published.releases.as_str(), RELEASES);
        assert_eq!(published.channels.as_str(), CHANNELS);
        let keys: serde_json::Value = serde_json::from_str(&published.keys).unwrap();
        assert!(keys["keys"].is_array());
        let cli = include_str!("../../../packages/cli/src/runtime/resolve.ts");
        assert!(
            cli.contains(&format!("export const RELEASES = '{RELEASES}';")),
            "the CLI finds releases elsewhere"
        );
    }
}
