//! The `RuntimeStore` port over folders (ADR 0021): the runtimes a computer keeps side by side, in
//! the user's folder and an installer's, each copy in the folder of its version, and the facts
//! recorded of them in the user's, one file each. And the `Runs` port, over their programs, and on
//! Windows whether an installed launcher opens `qordia://` links.
#![forbid(unsafe_code)]

mod copies;
mod facts;
#[cfg(windows)]
mod links;
mod programs;
mod published;

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use qordia_core::{Limit, Timestamp};
use qordia_policy::RUNTIME_FOLDER;
use qordia_releases::{Fact, Facts, Keeper, Kept, Listing, Release, RuntimeStore, StoreError};
use qordia_runtime::{Installed, inside};
use qordia_types::policy_v1::UpdateChannel;
use semver::Version;

#[cfg(windows)]
pub use links::{leave_links_to_launcher, links_open_launcher};
pub use published::Published;
use published::test_value;

/// The folder of the copies, in the user's folder and in an installer's.
const RUNTIMES: &str = "runtimes";

/// The folder of the facts, in the user's folder.
const FACTS: &str = "facts";

/// The user's folder of runtimes and facts, if the computer names a folder for local data:
/// `%LOCALAPPDATA%\Qordia` on Windows, `~/Library/Application Support/Qordia` on macOS, and
/// `~/.local/share/qordia` on Linux. In a debug build, `QORDIA_TEST_USER_FOLDER` may name another,
/// for tests.
#[must_use]
pub fn user_folder() -> Option<PathBuf> {
    if let Some(folder) = test_value("QORDIA_TEST_USER_FOLDER") {
        return Some(PathBuf::from(folder));
    }
    let name = if cfg!(target_os = "linux") {
        "qordia"
    } else {
        "Qordia"
    };
    dirs::data_local_dir().map(|local| local.join(name))
}

/// The folder where the installer of the launcher `launcher` keeps runtimes: the launcher's own
/// on Windows, and `/Library/Application Support/Qordia` on macOS. None elsewhere, as no installer
/// keeps runtimes there, and where it is the user's folder `user`, as when an installer for the
/// user puts the launcher there: its copies are the user's.
#[must_use]
pub fn installer_folder(launcher: &Path, user: &Path) -> Option<PathBuf> {
    let folder = if cfg!(windows) {
        launcher.parent().map(Path::to_path_buf)
    } else if cfg!(target_os = "macos") {
        Some(PathBuf::from("/Library/Application Support/Qordia"))
    } else {
        None
    }?;
    let same = match (folder.canonicalize(), user.canonicalize()) {
        (Ok(folder), Ok(user)) => folder == user,
        _ => folder == user,
    };
    (!same).then_some(folder)
}

/// Who the launcher `launcher` was installed for: the whole computer where it is outside the
/// user's home folder, as in Program Files or `/Applications`, or where that folder cannot be
/// found.
#[must_use]
pub fn installed_for(launcher: &Path) -> Installed {
    let home = dirs::home_dir().and_then(|home| home.canonicalize().ok());
    match home {
        Some(home) if inside(&home, launcher).is_ok() => Installed::User,
        _ => Installed::Computer,
    }
}

/// The runtimes kept in the user's folder and in an installer's, and the facts recorded in the
/// user's.
#[derive(Clone, Debug)]
pub struct FolderStore {
    user: PathBuf,
    installer: Option<PathBuf>,
}

impl FolderStore {
    /// The store of the user's folder `user`, such as `%LOCALAPPDATA%\Qordia`, and of
    /// `installer`, the folder of an installer that keeps runtimes too, if there is one. Each holds
    /// `runtimes`, with a copy in the folder of each version; the user's holds `facts` too.
    #[must_use]
    pub const fn new(user: PathBuf, installer: Option<PathBuf>) -> Self {
        Self { user, installer }
    }

    /// The program `program`, as its release's statement names it, of the copy `kept`, once links
    /// are followed.
    ///
    /// # Errors
    ///
    /// When it cannot be found, or leads out of the copy's runtime.
    pub fn program(&self, kept: &Kept, program: &str) -> Result<PathBuf, StoreError> {
        let runtime = self.copy(kept)?.join(RUNTIME_FOLDER);
        let root = runtime
            .canonicalize()
            .map_err(|error| failed(&runtime, &error))?;
        inside(&root, &root.join(program)).map_err(|error| failed(&runtime.join(program), &error))
    }

    /// The folder of the copy `kept`.
    fn copy(&self, kept: &Kept) -> Result<PathBuf, StoreError> {
        let runtimes = self.runtimes(kept.keeper);
        let runtimes = runtimes.ok_or_else(|| StoreError("no installer keeps runtimes".into()))?;
        Ok(runtimes.join(kept.version.to_string()))
    }

    /// The folder of the copies `keeper` keeps, if there is one.
    fn runtimes(&self, keeper: Keeper) -> Option<PathBuf> {
        match keeper {
            Keeper::User => Some(self.user.join(RUNTIMES)),
            Keeper::Installer => self.installer.as_ref().map(|folder| folder.join(RUNTIMES)),
        }
    }
}

impl RuntimeStore for FolderStore {
    /// The copies in each folder that can be read: one that cannot keeps none that runs.
    fn kept(&self) -> Result<Vec<Kept>, StoreError> {
        let mut kept = Vec::new();
        for keeper in [Keeper::Installer, Keeper::User] {
            let Some(runtimes) = self.runtimes(keeper) else {
                continue;
            };
            match copies::versions(&runtimes) {
                Ok(versions) => {
                    kept.extend(versions.into_iter().map(|version| Kept { version, keeper }));
                }
                Err(error) => tracing::warn!(%error, "kept runtimes passed over"),
            }
        }
        Ok(kept)
    }

    fn facts(&self, channel: UpdateChannel) -> Result<Facts, StoreError> {
        facts::read(&self.user.join(FACTS), channel)
    }

    fn listing(&self, kept: &Kept) -> Result<Result<Listing, String>, StoreError> {
        copies::listing(&self.copy(kept)?)
    }

    fn keep(&self, release: &Release) -> Result<(), StoreError> {
        copies::keep(&self.user.join(RUNTIMES), release)
    }

    fn record(&self, fact: &Fact, at: Timestamp) -> Result<(), StoreError> {
        facts::record(&self.user.join(FACTS), fact, at)
    }

    fn remove(&self, version: &Version) -> Result<(), StoreError> {
        copies::remove(&self.user.join(RUNTIMES), version)
    }
}

/// The entries of `folder`, none if there is no such folder: at most
/// [`Limit::RuntimeStoreEntries`].
fn entries(folder: &Path) -> Result<Vec<fs::DirEntry>, StoreError> {
    let read = match fs::read_dir(folder) {
        Ok(read) => read,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(failed(folder, &error)),
    };
    let most = Limit::RuntimeStoreEntries.max();
    let entries: Vec<fs::DirEntry> = read
        .take(most.saturating_add(1))
        .collect::<Result<_, _>>()
        .map_err(|error| failed(folder, &error))?;
    if entries.len() > most {
        let folder = folder.display();
        return Err(StoreError(format!("{folder} holds over {most} entries")));
    }
    Ok(entries)
}

/// The name of the entry `entry`, if it is a version.
fn version_of(entry: &fs::DirEntry) -> Option<Version> {
    Version::parse(entry.file_name().to_str()?).ok()
}

/// A name that starts `what`, such as `.keeping-`, for a file or folder of this process alone,
/// and that is never a version: what is written there is moved into place once whole.
fn unique(what: &str) -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let next = NEXT.fetch_add(1, Ordering::Relaxed);
    format!("{what}{}-{next}", std::process::id())
}

/// Removes the file or folder at `path`, if it can: what is left the next keep removes.
fn remove_quietly(path: &Path) {
    let removed = if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
    if let Err(error) = removed {
        tracing::debug!(path = %path.display(), %error, "not removed yet");
    }
}

fn failed(path: &Path, error: &std::io::Error) -> StoreError {
    StoreError(format!("{}: {error}", path.display()))
}

#[cfg(test)]
mod tests;
