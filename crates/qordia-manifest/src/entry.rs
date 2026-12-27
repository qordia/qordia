//! How a desk lists a module: where it comes from, and what the desk lets it have.

use std::collections::{BTreeMap, BTreeSet};

use qordia_types::manifest_v1::Permission;
use url::Url;

use crate::hotkey::Hotkey;
use crate::integrity::Integrity;

/// A module the desk lists. What the module is and asks for is in its own manifest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleEntry {
    /// Where it comes from.
    pub source: ModuleSource,
    /// Whether the desk lists it in `extensions`, as a program to start, and not in `modules`.
    pub extension: bool,
    /// The most it may have, when the desk lists any (`permissions`).
    pub permissions: Option<BTreeSet<Permission>>,
    /// The roles whose users have it, all of them the desk's, or none for everyone.
    pub roles: BTreeSet<String>,
    /// Values for its settings, by name, not yet checked against those it declares.
    pub settings: serde_json::Map<String, serde_json::Value>,
    /// Keys for its commands, by command id, not yet checked against those it contributes.
    pub hotkeys: BTreeMap<String, Hotkey>,
    /// Icons for its dock items, each an [`image`](crate::image()), by item id, not yet checked against
    /// those it contributes.
    pub icons: BTreeMap<String, Url>,
}

impl ModuleEntry {
    /// The npm package `name`, listed with nothing more.
    #[must_use]
    pub fn package(name: &str) -> Self {
        Self {
            source: ModuleSource::Package(name.to_owned()),
            extension: false,
            permissions: None,
            roles: BTreeSet::new(),
            settings: serde_json::Map::new(),
            hotkeys: BTreeMap::new(),
            icons: BTreeMap::new(),
        }
    }
}

/// Where a module comes from. Each holds a `qordia-module.json`, a `.tgz` once unpacked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModuleSource {
    /// An npm package, by name, such as `@qordia/dock`.
    Package(String),
    /// A local folder, as a `file:` URL ending in `/`: one inside the manifest's folder, or the
    /// runtime's own inspector's.
    Folder(Url),
    /// A folder on the network, ending in `/`: https, or http on a loopback host.
    Remote(Url),
    /// A module's `.tgz`, local or on the network, which runs only if it matches its integrity.
    Pinned {
        /// The `.tgz`.
        tarball: Url,
        /// What it hashes to.
        integrity: Integrity,
    },
}
