//! The folder the runtime keeps things in on this computer, in the folder of its identifier among
//! the local data, which the launcher reads too.

use std::path::PathBuf;

use qordia_types::policy_settings::PREFERENCE_DOMAIN;

use crate::Crashes;

/// What the runtime keeps on this computer beside desks' data, in the folder of its identifier,
/// `app.qordia.desktop`, among the local data: its log, audit and crash dump files, which
/// diagnostics collect.
pub struct LocalFolder {
    /// The version of the program that keeps it: the runtime's, or the launcher's.
    pub version: String,
    /// The folder, if it can be found.
    folder: Option<PathBuf>,
}

impl LocalFolder {
    /// What the runtime keeps, for the program of `version`.
    #[must_use]
    pub fn new(version: String) -> Self {
        let folder = dirs::data_local_dir().map(|local| local.join(PREFERENCE_DOMAIN));
        Self { version, folder }
    }

    /// The folder of the runtime's log files.
    #[must_use]
    pub fn logs(&self) -> Option<PathBuf> {
        self.within("logs")
    }

    /// The folder of the runtime's audit files.
    #[must_use]
    pub fn audit(&self) -> Option<PathBuf> {
        self.within("audit")
    }

    /// The folder of the copies of signed manifests, which desks open from while their servers are
    /// down.
    #[must_use]
    pub fn manifests(&self) -> Option<PathBuf> {
        self.within("manifests")
    }

    /// The runtime's crash dumps, in a folder of their own, as the runtime crashes before it
    /// knows its desk too.
    #[must_use]
    pub fn crashes(&self) -> Option<Crashes> {
        self.within("crashes").map(Crashes::new)
    }

    /// The folder of the files that tell programs on this computer where each desk's local bridge
    /// listens (docs/bridge.md).
    #[must_use]
    pub fn bridge(&self) -> Option<PathBuf> {
        self.within("bridge")
    }

    /// The file that keeps the id of this installation.
    #[must_use]
    pub fn installation(&self) -> Option<PathBuf> {
        self.within("installation")
    }

    fn within(&self, name: &str) -> Option<PathBuf> {
        self.folder.as_ref().map(|folder| folder.join(name))
    }
}
