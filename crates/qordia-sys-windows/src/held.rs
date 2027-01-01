//! A program's file, held as it is while it is checked and started.

use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;

use windows_sys::Win32::Storage::FileSystem::{
    FILE_NAME_NORMALIZED, FILE_SHARE_READ, GetFinalPathNameByHandleW, VOLUME_NAME_DOS,
};

use crate::signer::signer;

/// The longest path that Windows has, in UTF-16 units, with its NUL.
const LONGEST: usize = 1 << 15;

/// A file that nobody can change, move or delete while this lives. Windows still starts it.
#[derive(Debug)]
pub struct HeldFile {
    file: File,
    path: String,
}

impl HeldFile {
    /// Holds the file at `path`.
    ///
    /// # Errors
    ///
    /// When there is none, it cannot be read, something is writing it, or Windows does not tell where it
    /// is.
    pub fn open(path: &Path) -> io::Result<Self> {
        let mut how = OpenOptions::new();
        let file = how.read(true).share_mode(FILE_SHARE_READ).open(path)?;
        let path = real_path(&file)?;
        Ok(Self { file, path })
    }

    /// Where the file is once links are followed, with the names and the capitals the disk has:
    /// `C:\Tools\risk.exe`, or `\\?\UNC\server\...` when it is not on this computer.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The common name in the certificate that signed the file, or `None` when it holds no signature
    /// that Windows trusts, has changed since, or is signed only in a catalog of Windows. It asks
    /// nothing of the network, so a certificate is known as revoked only if Windows heard of it before.
    #[must_use]
    pub fn signer(&self) -> Option<String> {
        signer(&self.file, &self.path)
    }
}

#[allow(unsafe_code)]
fn real_path(file: &File) -> io::Result<String> {
    let mut path = vec![0_u16; LONGEST];
    let how = FILE_NAME_NORMALIZED | VOLUME_NAME_DOS;
    let room = u32::try_from(path.len()).unwrap_or(0);
    // SAFETY: the handle is open for as long as `file` is. Windows writes at most `room` units to `path`,
    // which has that many, and does not keep it.
    let length =
        unsafe { GetFinalPathNameByHandleW(file.as_raw_handle(), path.as_mut_ptr(), room, how) };
    let length = usize::try_from(length).unwrap_or(0);
    let path = path.get(..length).filter(|path| !path.is_empty());
    let path = path.ok_or_else(io::Error::last_os_error)?;
    let path = String::from_utf16(path).map_err(io::Error::other)?;
    let short = path
        .strip_prefix(r"\\?\")
        .filter(|it| !it.starts_with(r"UNC\"));
    Ok(short.unwrap_or(&path).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A copy of this test's own program, in the folder `app` of one that goes with it.
    fn program() -> (tempfile::TempDir, std::path::PathBuf) {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("app").join("tool.exe");
        std::fs::create_dir(file.parent().unwrap()).unwrap();
        std::fs::copy(std::env::current_exe().unwrap(), &file).unwrap();
        (folder, file)
    }

    #[test]
    fn a_held_file_stays_as_it_is() {
        let (whole, file) = program();
        let folder = whole.path();
        let held = HeldFile::open(&file).unwrap();
        assert!(OpenOptions::new().write(true).open(&file).is_err());
        assert!(std::fs::remove_file(&file).is_err());
        assert!(std::fs::rename(&file, folder.join("other.exe")).is_err());
        assert!(std::fs::rename(folder.join("app"), folder.join("other")).is_err());
        drop(held);
        let writing = OpenOptions::new().write(true).open(&file).unwrap();
        assert!(HeldFile::open(&file).is_err(), "it is being written");
        drop(writing);
    }

    #[test]
    fn a_files_real_path_has_no_links_and_the_disks_capitals() {
        let (folder, file) = program();
        let odd = folder.path().join("APP").join(".").join("TOOL.EXE");
        let held = HeldFile::open(&odd).unwrap();
        let real = std::fs::canonicalize(&file).unwrap();
        let real = real
            .to_str()
            .unwrap()
            .strip_prefix(r"\\?\")
            .unwrap()
            .to_owned();
        assert_eq!(held.path(), real);
        assert_eq!(held.signer(), None, "nobody signed it");
        drop(held);
        folder.close().unwrap();
        assert!(HeldFile::open(&file).is_err());
    }
}
