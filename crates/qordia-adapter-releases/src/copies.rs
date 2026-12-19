//! The copies in a folder `runtimes`: each in the folder of its version, written beside it and
//! moved into place whole, and moved aside before it is removed, so that no copy is ever half
//! there.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::time::Duration;

use qordia_core::Limit;
use qordia_manifest::is_plain_path;
use qordia_policy::{RUNTIME_FOLDER, SIGNATURE_FILE, STATEMENT_FILE};
use qordia_releases::{Listing, Release, StoreError};
use qordia_runtime::{ListError, ReadError, list_files, read_file};
use semver::Version;

use crate::{entries, failed, remove_quietly, unique, version_of};

/// What a keep writes into, and a removal moves a copy to, before their names.
const KEEPING: &str = ".keeping-";
const REMOVING: &str = ".removing-";

/// How many times a folder is moved before a refusal stands, waiting twice as long each time from
/// [`FIRST_WAIT`]: about five seconds in all.
const MOVE_TRIES: u32 = 8;
const FIRST_WAIT: Duration = Duration::from_millis(20);

/// How long what a keep or a removal left, as its process ended first, stays before the next keep
/// removes it: longer than any keep takes.
const LEFT_FOR: Duration = Duration::from_hours(1);

/// The versions kept in `runtimes`: each folder named as one.
pub(crate) fn versions(runtimes: &Path) -> Result<Vec<Version>, StoreError> {
    let copy = |entry: fs::DirEntry| {
        let version = version_of(&entry)?;
        entry.file_type().ok()?.is_dir().then_some(version)
    };
    Ok(entries(runtimes)?.into_iter().filter_map(copy).collect())
}

/// What the copy in `folder` holds, or why it is not whole.
pub(crate) fn listing(folder: &Path) -> Result<Result<Listing, String>, StoreError> {
    let statement = part(folder, STATEMENT_FILE, Limit::RuntimeStatementBytes)?;
    let signature = part(folder, SIGNATURE_FILE, Limit::SignatureBytes)?;
    let found = files(&folder.join(RUNTIME_FOLDER))?;
    Ok(match (statement, signature, found) {
        (Ok(statement), Ok(signature), Ok(found)) => Ok(Listing {
            statement,
            signature,
            found,
        }),
        (Err(why), _, _) | (_, Err(why), _) | (_, _, Err(why)) => Err(why),
    })
}

/// The file `name` in `folder`, of at most `most` bytes, or why the copy is not whole without it.
fn part(folder: &Path, name: &str, most: Limit) -> Result<Result<Vec<u8>, String>, StoreError> {
    let path = folder.join(name);
    match read_file(&path, most.max()) {
        Ok(bytes) => Ok(Ok(bytes)),
        Err(ReadError::TooLarge { max }) => Ok(Err(format!("its {name} is over {max} bytes"))),
        Err(ReadError::Io(error)) if error.kind() == ErrorKind::NotFound => {
            Ok(Err(format!("it lacks its {name}")))
        }
        Err(ReadError::Io(error)) => Err(failed(&path, &error)),
    }
}

/// The path and size of each file of the runtime in `folder`, or why the copy is not whole.
fn files(folder: &Path) -> Result<Result<Vec<(String, u64)>, String>, StoreError> {
    let listed = match list_files(folder, Limit::RuntimeFiles.max()) {
        Ok(listed) => listed,
        Err(error @ ListError::TooMany { .. }) => return Ok(Err(error.to_string())),
        Err(ListError::Io(error)) if error.kind() == ErrorKind::NotFound => {
            return Ok(Err(format!("it lacks its {RUNTIME_FOLDER}")));
        }
        Err(ListError::Io(error)) => return Err(failed(folder, &error)),
    };
    // A link could lead out of the copy, so it holds only regular files, as the CLI's does.
    if let Some(link) = listed.iter().find(|file| !file.regular) {
        return Ok(Err(format!("its {} is not a regular file", link.path)));
    }
    Ok(Ok(listed
        .into_iter()
        .map(|file| (file.path, file.bytes))
        .collect()))
}

/// Keeps `release` in `runtimes`, unless a copy of its version is there.
pub(crate) fn keep(runtimes: &Path, release: &Release) -> Result<(), StoreError> {
    let into = runtimes.join(release.version.to_string());
    if into.try_exists().map_err(|error| failed(&into, &error))? {
        return Ok(());
    }
    fs::create_dir_all(runtimes).map_err(|error| failed(runtimes, &error))?;
    sweep(runtimes, LEFT_FOR);
    let staging = runtimes.join(unique(KEEPING));
    let kept = write(&staging, release).and_then(|()| move_folder(&staging, &into));
    if let Err(error) = kept {
        remove_quietly(&staging);
        // Unless another process kept the version first.
        if !into.is_dir() {
            return Err(failed(&into, &error));
        }
    }
    Ok(())
}

/// Writes `release` into the new folder `staging`.
fn write(staging: &Path, release: &Release) -> std::io::Result<()> {
    let runtime = staging.join(RUNTIME_FOLDER);
    fs::create_dir_all(&runtime)?;
    for file in &release.files {
        // So that a file is written nowhere else.
        if !is_plain_path(&file.path) {
            let why = format!("{} is not a path of plain names", file.path);
            return Err(std::io::Error::new(ErrorKind::InvalidInput, why));
        }
        let path = runtime.join(&file.path);
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(&path, &file.bytes)?;
        #[cfg(unix)]
        if file.executable {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
        }
    }
    fs::write(staging.join(STATEMENT_FILE), &release.statement)?;
    fs::write(staging.join(SIGNATURE_FILE), &release.signature)
}

/// Removes the copy of `version` from `runtimes`, if there is one.
pub(crate) fn remove(runtimes: &Path, version: &Version) -> Result<(), StoreError> {
    let copy = runtimes.join(version.to_string());
    let aside = runtimes.join(unique(REMOVING));
    match move_folder(&copy, &aside) {
        Ok(()) => {
            remove_quietly(&aside);
            Ok(())
        }
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(failed(&copy, &error)),
    }
}

/// Moves the folder `from` to `to`, which is not there. Windows refuses to while another program
/// has a file in it open, as an antivirus does a program just written, so it tries again a few
/// times, unless `to` is there by then.
fn move_folder(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut wait = FIRST_WAIT;
    for _ in 1..MOVE_TRIES {
        match fs::rename(from, to) {
            Err(error) if error.kind() == ErrorKind::PermissionDenied && !to.exists() => {
                std::thread::sleep(wait);
                wait = wait.saturating_mul(2);
            }
            moved => return moved,
        }
    }
    fs::rename(from, to)
}

/// Removes what a keep or a removal left in `runtimes` over `left_for` ago.
pub(crate) fn sweep(runtimes: &Path, left_for: Duration) {
    let Ok(entries) = entries(runtimes) else {
        return;
    };
    for entry in entries {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let left = [KEEPING, REMOVING]
            .iter()
            .any(|what| name.starts_with(what));
        let modified = entry.metadata().and_then(|metadata| metadata.modified());
        let age = modified.ok().and_then(|at| at.elapsed().ok());
        if left && age.is_some_and(|age| age >= left_for) {
            remove_quietly(&entry.path());
        }
    }
}
