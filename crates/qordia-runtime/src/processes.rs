//! The `Processes` port: the programs of the desk's extensions.

use std::path::{Path, PathBuf};

use qordia_core::AppId;

/// What runs an extension.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Program {
    /// A binary, at its path.
    Binary(PathBuf),
    /// A script, at its path, that the `node` on the computer's path runs.
    Node(PathBuf),
}

impl Program {
    /// The file of the binary or the script.
    #[must_use]
    pub fn file(&self) -> &Path {
        match self {
            Self::Binary(file) | Self::Node(file) => file,
        }
    }
}

/// A program that ended: its process, and its exit code if it had one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ended {
    /// The id of its process.
    pub pid: u32,
    /// Its exit code, if it had one.
    pub code: Option<i32>,
}

/// The `Processes` port: starts the programs of extensions, and ends them.
pub trait Processes: Send + Sync {
    /// Starts `program`, of the extension `extension`, in its folder, telling it where the desk's
    /// bridge is and a secret to join it as `extension` with, once, that no other program has.
    /// Returns the id of its process. It must not block or call back into the runtime.
    ///
    /// # Errors
    ///
    /// Why it could not start, for people.
    fn start(&self, extension: &AppId, program: &Program) -> Result<u32, String>;

    /// Whether it may start programs: once the desk's bridge is open, until it closes.
    fn ready(&self) -> bool;

    /// Ends the process `pid` if it runs still, without waiting for it. Its end is reported as
    /// any other.
    fn stop(&self, pid: u32);

    /// The processes it started that ended since it was last asked, each reported once.
    fn ended(&self) -> Vec<Ended>;
}
