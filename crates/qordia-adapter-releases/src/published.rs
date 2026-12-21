//! Where Qordia's releases are published, or the mirror policy names, and the keys that sign them:
//! built in, or in a debug build, what the environment names for tests.

use qordia_core::Clock;
use qordia_policy::RUNTIME_PLATFORM;
use qordia_runtime::{Fetch, Releases, Runtimes};
use url::Url;

use crate::FolderStore;

/// The keys that sign releases, as a JSON Web Key Set, which the CLI trusts too.
const KEYS: &str = include_str!("../../../packages/cli/runtime-keys.json");

/// Where releases are, each in `v<version>/`, as the CLI finds them too.
const RELEASES: &str = "https://github.com/qordia/qordia/releases/download/";

/// Where the channels' files are, each `<channel>.json` and `<channel>-broad.json`.
const CHANNELS: &str = "https://qordia.app/releases/";

/// Where releases are published, and the keys that sign them.
#[derive(Clone, Debug)]
pub struct Published {
    /// The keys that sign releases, as a JSON Web Key Set.
    pub keys: String,
    /// Where releases are, each in `v<version>/`.
    pub releases: Url,
    /// Where the channels' files are.
    pub channels: Url,
}

impl Published {
    /// Qordia's, or the folder `mirror` that policy's `UpdateMirrorUrl` names, which holds both the
    /// releases and the channels' files. In a debug build, for tests, `QORDIA_TEST_RELEASE_KEYS`
    /// may give other keys.
    ///
    /// # Errors
    ///
    /// When a built-in place is not a URL, which a test catches.
    pub fn qordia(mirror: Option<&Url>) -> Result<Self, String> {
        let built_in = |raw: &str| Url::parse(raw).map_err(|error| format!("{raw}: {error}"));
        let (releases, channels) = match mirror {
            Some(mirror) => (mirror.clone(), mirror.clone()),
            None => (built_in(RELEASES)?, built_in(CHANNELS)?),
        };
        Ok(Self {
            keys: test_value("QORDIA_TEST_RELEASE_KEYS").unwrap_or_else(|| KEYS.to_owned()),
            releases,
            channels,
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
        let published = Published::qordia(None).unwrap();
        assert_eq!(published.releases.as_str(), RELEASES);
        assert_eq!(published.channels.as_str(), CHANNELS);
        let mirror = Url::parse("file:///C:/Mirror/").unwrap();
        let mirrored = Published::qordia(Some(&mirror)).unwrap();
        assert_eq!(
            (mirrored.releases, mirrored.channels),
            (mirror.clone(), mirror)
        );
        let keys: serde_json::Value = serde_json::from_str(&published.keys).unwrap();
        assert!(keys["keys"].is_array());
        let cli = include_str!("../../../packages/cli/src/runtime/resolve.ts");
        let repository = "qordia/qordia";
        let releases =
            "export const RELEASES = `https://github.com/${REPOSITORY}/releases/download/`;";
        assert_eq!(
            RELEASES,
            format!("https://github.com/{repository}/releases/download/")
        );
        assert!(
            cli.contains(&format!("export const REPOSITORY = '{repository}';"))
                && cli.contains(releases),
            "the CLI finds releases elsewhere"
        );
    }
}
