//! A module's or a theme's `.tgz`, as npm packs it, read in memory: only files and folders, each
//! inside the folder that holds the rest, within the limits on their number and size.

use std::collections::BTreeSet;
use std::io::Read;

use flate2::bufread::GzDecoder;
use qordia_core::Limit;
use qordia_manifest::is_plain_name;
use tar::EntryType;

/// The files of the `.tgz` `bytes`, each by its path inside the folder that holds the rest, which
/// npm names `package`, with `/` between its parts.
///
/// # Errors
///
/// Why the `.tgz` is refused: it is not one, holds an entry that is not a file or a folder, a path
/// that is not plain names inside that folder, or one path twice, holds more files or bytes than a
/// module may, or holds anything after the end of its archive, which other readers may unpack.
pub fn tgz_files(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    tgz_files_within(bytes, Limit::ModuleFiles, Limit::ModuleBytes)
}

/// The files of the `.tgz` `bytes`, as [`tgz_files`] reads a module's, within `count` files and
/// folders and `size` bytes unpacked: for a package that is no module, such as the runtime's.
///
/// # Errors
///
/// Why the `.tgz` is refused, as [`tgz_files`] says.
pub fn tgz_files_within(
    bytes: &[u8],
    count: Limit,
    size: Limit,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let most = size.max();
    // A byte past the most, to tell a .tgz that unpacks to more from one that reaches it.
    let cap = u64::try_from(most).map_or(u64::MAX, |most| most.saturating_add(1));
    let mut archive = tar::Archive::new(GzDecoder::new(bytes).take(cap));
    let files = entries(&mut archive, count, most);
    let mut rest = archive.into_inner();
    let mut after = Vec::new();
    let read = rest.read_to_end(&mut after);
    if rest.limit() == 0 {
        return Err(format!("it unpacks to more than {most} bytes"));
    }
    let files = files?;
    let ended = read.is_ok() && after.iter().all(|byte| *byte == 0);
    if !ended || !rest.into_inner().into_inner().is_empty() {
        return Err("it holds more after the end of its archive".to_owned());
    }
    once_each(&files)?;
    Ok(files)
}

/// Fails when two of `files` have one path, as a folder that does not tell capitals from small
/// letters sees it: the runtime and npm keep the last, though the check may read the first.
fn once_each(files: &[(String, Vec<u8>)]) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    match files
        .iter()
        .find(|(path, _)| !seen.insert(path.to_lowercase()))
    {
        Some((path, _)) => Err(format!("{path} is in it more than once")),
        None => Ok(()),
    }
}

/// The files of `archive`, of `limit` files and folders and `most_bytes` bytes at most.
fn entries(
    archive: &mut tar::Archive<impl Read>,
    limit: Limit,
    most_bytes: usize,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let entries = archive.entries().map_err(|error| error.to_string())?;
    let most = limit.max();
    let mut files = Vec::new();
    for (count, entry) in entries.take(most.saturating_add(1)).enumerate() {
        if count == most {
            return Err(format!("it holds more than {most} files and folders"));
        }
        let mut entry = entry.map_err(|error| error.to_string())?;
        let kind = entry.header().entry_type();
        let raw = entry.path_bytes().into_owned();
        let path = match entry_path(&raw)? {
            Some(path) => path,
            // The folder that holds the rest, and what describes the whole archive.
            None if kind.is_dir() || kind == EntryType::XGlobalHeader => continue,
            None => {
                return Err(format!(
                    "`{}` is not in a folder, as a package's .tgz holds its files, as npm packs them",
                    raw.escape_ascii()
                ));
            }
        };
        match kind {
            EntryType::Directory => {}
            EntryType::Regular | EntryType::Continuous => {
                // Sized up front, as a runtime's files are large. A header that says more than
                // the entry holds fails just below, so this takes no more than once what the
                // archive may unpack to.
                let size = usize::try_from(entry.size()).unwrap_or(usize::MAX);
                let mut bytes = Vec::with_capacity(size.min(most_bytes));
                entry
                    .read_to_end(&mut bytes)
                    .map_err(|error| error.to_string())?;
                if u64::try_from(bytes.len()).ok() != Some(entry.size()) {
                    return Err("the .tgz ends too soon".to_owned());
                }
                files.push((path, bytes));
            }
            _ => {
                return Err(format!(
                    "{path} is a {kind:?}, and a package holds only files and folders"
                ));
            }
        }
    }
    Ok(files)
}

/// The path of an entry of a `.tgz` inside the folder that holds the rest, or `None` for a path
/// with no folder.
fn entry_path(raw: &[u8]) -> Result<Option<String>, String> {
    let not_plain = || {
        let problem = "is not a path inside the module whose every part is a plain name";
        format!("`{}` {problem}", raw.escape_ascii())
    };
    Limit::BundlePathBytes
        .check(raw.len())
        .map_err(|_| not_plain())?;
    let text = std::str::from_utf8(raw).map_err(|_| not_plain())?;
    let parts: Vec<&str> = text
        .strip_suffix('/')
        .unwrap_or(text)
        .split('/')
        .skip(1)
        .collect();
    if !parts.iter().all(|part| is_plain_name(part)) {
        return Err(not_plain());
    }
    Ok((!parts.is_empty()).then(|| parts.join("/")))
}
