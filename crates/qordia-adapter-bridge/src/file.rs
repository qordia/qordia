//! The bridge file: where a running desk's bridge listens, and the secret of each of its apps of
//! `type` `other` (`schemas/bridge.v1.json`). Only the user may read it: on Windows and macOS its
//! folder is in the user's profile, which only they may open, and elsewhere the folder and the
//! file are made so.

use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::thread;

use core::time::Duration;
use qordia_core::backoff;
use qordia_types::BridgeFile;

/// The bridge file of the desk `desk` in `folder`.
pub(crate) fn bridge_file(folder: &Path, desk: &str) -> PathBuf {
    folder.join(format!("{desk}.json"))
}

/// Removes the bridge file of the desk `desk` from `folder`, which a desk that crashed left
/// behind, for a desk that opens no bridge.
pub fn forget_bridge_file(folder: &Path, desk: &str) {
    remove_bridge_file(&bridge_file(folder, desk));
}

/// Writes `file` to `path` whole: programs read the old file or the new one, never part of one.
pub(crate) fn write_bridge_file(path: &Path, file: &BridgeFile) -> io::Result<()> {
    let folder = path.parent().ok_or_else(|| io::Error::other("no folder"))?;
    make_private_folder(folder)?;
    let text = serde_json::to_vec_pretty(file).map_err(io::Error::other)?;
    let partial = path.with_extension("json.partial");
    let mut out = private_file(&partial)?;
    out.write_all(&text)?;
    out.sync_all()?;
    drop(out);
    patiently(|| fs::rename(&partial, path))
}

/// Removes the file at `path`, if there is one.
pub(crate) fn remove_bridge_file(path: &Path) {
    if let Err(error) = patiently(|| fs::remove_file(path))
        && error.kind() != io::ErrorKind::NotFound
    {
        tracing::warn!(%error, path = %path.display(), "cannot remove the bridge file");
    }
}

/// Runs `step`, and again after each of a few short waits while it fails: on Windows, a program
/// that reads the file without letting others delete it holds it for a moment.
fn patiently(step: impl Fn() -> io::Result<()>) -> io::Result<()> {
    for wait in backoff(Duration::from_millis(25), 5) {
        match step() {
            Err(error) if error.kind() != io::ErrorKind::NotFound => thread::sleep(wait),
            done => return done,
        }
    }
    step()
}

#[cfg(unix)]
fn make_private_folder(folder: &Path) -> io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)?;
    fs::set_permissions(folder, fs::Permissions::from_mode(0o700))
}

#[cfg(not(unix))]
fn make_private_folder(folder: &Path) -> io::Result<()> {
    fs::create_dir_all(folder)
}

fn private_file(path: &Path) -> io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    options.open(path)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use qordia_types::BridgeDesk;

    use super::*;

    fn file() -> BridgeFile {
        BridgeFile {
            desk: BridgeDesk {
                id: "acme".to_owned(),
                name: "Acme".to_owned(),
            },
            pid: 42,
            url: "ws://127.0.0.1:5000".to_owned(),
            apps: BTreeMap::from([("prices".to_owned(), "s".to_owned())]),
        }
    }

    #[test]
    fn the_file_is_written_whole_read_back_and_removed() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("bridge").join("acme.json");
        write_bridge_file(&path, &file()).unwrap();
        write_bridge_file(&path, &file()).unwrap();
        let read: BridgeFile = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(read, file());
        assert!(!path.with_extension("json.partial").exists());
        remove_bridge_file(&path);
        assert!(!path.exists());
        remove_bridge_file(&path);
    }

    #[cfg(unix)]
    #[test]
    fn only_the_user_may_read_it() {
        use std::os::unix::fs::PermissionsExt as _;
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("bridge").join("acme.json");
        write_bridge_file(&path, &file()).unwrap();
        let mode = |at: &Path| fs::metadata(at).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(path.parent().unwrap()), 0o700);
    }
}
