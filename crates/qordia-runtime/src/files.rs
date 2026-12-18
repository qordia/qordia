//! Reading local files with a cap on their size, and inside the folder they belong to, and listing
//! the files below a folder.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use url::Url;

/// Why [`read_file`] failed.
#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    /// The file could not be opened or read, or is not a regular file.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// The file is larger than allowed.
    #[error("the file is larger than {max} bytes")]
    TooLarge {
        /// The cap.
        max: usize,
    },
}

/// The file `file` once links and junctions are followed, when it is in the folder `root`, which
/// is canonical: so that a link cannot lead out of the folder.
///
/// # Errors
///
/// When the file cannot be found, or is outside `root`.
pub fn inside(root: &Path, file: &Path) -> std::io::Result<PathBuf> {
    let real = file.canonicalize()?;
    if real.starts_with(root) {
        Ok(real)
    } else {
        Err(invalid("it is outside its folder"))
    }
}

/// Reads a regular file of at most `max_bytes`. The size is checked before reading, and the
/// read stops one byte past the cap in case the file grows meanwhile.
///
/// # Errors
///
/// [`ReadError::Io`] when the file cannot be read or is not a regular file, and
/// [`ReadError::TooLarge`] when it is larger than `max_bytes`.
pub fn read_file(path: &Path, max_bytes: usize) -> Result<Vec<u8>, ReadError> {
    let file = std::fs::File::open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(invalid("not a regular file").into());
    }
    let too_large = ReadError::TooLarge { max: max_bytes };
    let len = usize::try_from(metadata.len()).unwrap_or(usize::MAX);
    if len > max_bytes {
        return Err(too_large);
    }
    let mut body = Vec::with_capacity(len);
    let cap = u64::try_from(max_bytes)
        .unwrap_or(u64::MAX)
        .saturating_add(1);
    file.take(cap).read_to_end(&mut body)?;
    if body.len() > max_bytes {
        return Err(too_large);
    }
    Ok(body)
}

/// A file [`list_files`] found below a folder.
#[derive(Debug, PartialEq, Eq)]
pub struct ListedFile {
    /// Its path from the folder, with `/` between folders.
    pub path: String,
    /// Its size, or a link's own.
    pub bytes: u64,
    /// Whether it is a regular file, not a link or a junction.
    pub regular: bool,
}

/// Why [`list_files`] failed.
#[derive(Debug, thiserror::Error)]
pub enum ListError {
    /// A folder could not be read, or a name is not Unicode.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// It holds more files and folders than allowed.
    #[error("it holds over {max} files and folders")]
    TooMany {
        /// The cap.
        max: usize,
    },
}

/// Every file below the folder `root`, in no order, with a bounded walk: every file and folder
/// counts towards `max`. A link is listed as a file, whatever it leads to.
///
/// # Errors
///
/// [`ListError::TooMany`] past `max` files and folders, and [`ListError::Io`] when a folder cannot
/// be read.
pub fn list_files(root: &Path, max: usize) -> Result<Vec<ListedFile>, ListError> {
    let mut walk = Walk {
        listed: Vec::new(),
        folders: vec![(root.to_path_buf(), String::new())],
        left: max,
        max,
    };
    for _ in 0..=max {
        let Some((folder, prefix)) = walk.folders.pop() else {
            return Ok(walk.listed);
        };
        for entry in fs::read_dir(&folder)? {
            walk.add(&entry?, &prefix)?;
        }
    }
    Err(ListError::TooMany { max })
}

/// A walk of a folder: what it has listed, the folders it has still to list, and how many more
/// files and folders it may meet, of `max`.
struct Walk {
    listed: Vec<ListedFile>,
    folders: Vec<(PathBuf, String)>,
    left: usize,
    max: usize,
}

impl Walk {
    /// Lists `entry`, of the folder at `prefix`, or keeps it to list if it is a folder.
    fn add(&mut self, entry: &fs::DirEntry, prefix: &str) -> Result<(), ListError> {
        let too_many = ListError::TooMany { max: self.max };
        self.left = self.left.checked_sub(1).ok_or(too_many)?;
        let name = entry.file_name().into_string();
        let name = name.map_err(|_| invalid("a file's name is not Unicode"))?;
        let path = format!("{prefix}{name}");
        // Of the entry itself, not of what a link leads to.
        let metadata = entry.metadata()?;
        if metadata.is_dir() {
            self.folders.push((entry.path(), format!("{path}/")));
        } else {
            let (bytes, regular) = (metadata.len(), metadata.is_file());
            self.listed.push(ListedFile {
                path,
                bytes,
                regular,
            });
        }
        Ok(())
    }
}

pub(crate) fn invalid(reason: &'static str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidInput, reason)
}

/// The `file:` URL of the file at `path`, once links and junctions are followed.
pub(crate) fn real_file_url(path: &Path) -> std::io::Result<Url> {
    file_url(&path.canonicalize()?)
}

/// The `file:` URL of the file at `path`, as given.
pub(crate) fn file_url(path: &Path) -> std::io::Result<Url> {
    let absolute = std::path::absolute(path)?;
    Url::from_file_path(&absolute)
        .map_err(|()| invalid("the path cannot be expressed as a file URL"))
}
