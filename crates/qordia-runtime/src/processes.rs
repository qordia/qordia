//! The `Processes` port: the programs of the desk's extensions, and those of its native apps.

use std::path::{Path, PathBuf};

use qordia_core::{AppId, ErrorCode, InstanceId};
use qordia_manifest::Native;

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

/// Why the program of a native app does not start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotStarted {
    /// What kind of reason.
    pub code: ErrorCode,
    /// Why, for people.
    pub reason: String,
    /// Where the program is, as far as it was found.
    pub path: String,
}

/// What became of a program since the runtime last asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum News {
    /// The program of an extension ended.
    Extension(Ended),
    /// Why the program of the native app cannot start on this computer, if so.
    Checked(AppId, Option<String>),
    /// What became of this instance of a native app.
    Native(InstanceId, Became),
}

/// What became of a native app that the runtime had start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Became {
    /// It runs, from the program at this path.
    Started(String),
    /// It did not start.
    Refused(NotStarted),
    /// Its program ended, with every one that it started.
    Ended,
}

/// The `Processes` port: starts the programs of extensions and of native apps, and ends them. No call
/// may block or call back into the runtime.
pub trait Processes: Send + Sync {
    /// Starts `program`, of the extension `extension`, in its folder, telling it where the desk's
    /// bridge is and a secret to join it as `extension` with, once, that no other program has.
    /// Returns the id of its process.
    ///
    /// # Errors
    ///
    /// Why it could not start, for people.
    fn start(&self, extension: &AppId, program: &Program) -> Result<u32, String>;

    /// Whether the desk's bridge is open, which the programs of extensions need, and native apps that
    /// speak FDC3.
    fn ready(&self) -> bool;

    /// Ends the process `pid` of an extension if it runs still, without waiting for it. Its end is
    /// reported as any other.
    fn stop(&self, pid: u32);

    /// Finds out whether the program of the native app `app` can start.
    fn check(&self, app: &AppId, native: &Native);

    /// Starts `native`, the program of the app `app`, which runs as `instance`. One that speaks FDC3 is
    /// told where the desk's bridge is, if that is open, and a secret to join it as `instance` with for as
    /// long as it runs, that no other program has.
    fn begin(&self, instance: &InstanceId, app: &AppId, native: &Native);

    /// Whether `instance`, which it was to start, may run still: not once every program of it has ended,
    /// which [`Self::news`] has yet to tell.
    fn runs(&self, instance: &InstanceId) -> bool;

    /// Brings the windows of `instance` to the front.
    fn front(&self, instance: &InstanceId);

    /// Asks the windows of `instance` to close, as Task Manager does. Called until it ends, as it may have
    /// none yet, or one that waits for the answer to a dialog. Each is asked once, unless `anew` starts over.
    fn ask_to_close(&self, instance: &InstanceId, anew: bool);

    /// Ends every process of `instance`, with what it has not saved.
    fn end(&self, instance: &InstanceId);

    /// What became of the programs since it was last asked, in the order it happened, each reported
    /// once.
    fn news(&self) -> Vec<News>;
}
