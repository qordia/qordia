//! The program of a native app: where it is, whether the desk may start it, and its start. Its file is
//! held from before it is checked until it runs, so that what starts is what was checked.

use core::fmt::Display;
use std::io;
use std::path::{Path, PathBuf};

use qordia_core::ErrorCode;
use qordia_manifest::{
    Native, NativePath, ProgramRefusal, WindowsFolder, check_program, join_arguments,
};
use qordia_policy::NativeRules;
use qordia_runtime::{NotStarted, inside};
use qordia_sys_windows::{HeldFile, Job, SysError};
use url::Url;
use windows_registry::LOCAL_MACHINE;
use winsafe::{ExpandEnvironmentStrings, GetDriveType, SHGetKnownFolderPath, co};

use crate::launcher::{Pass, variables};

/// Where the installers of programs register them by name, for every user of the computer.
const APP_PATHS: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths";
/// `ERROR_SHARING_VIOLATION`.
const IN_USE: i32 = 32;
/// `ERROR_ELEVATION_REQUIRED`.
const NEEDS_ADMINISTRATOR: u32 = 740;

/// Why a program does not start: what kind of reason, and the reason.
type Why = (ErrorCode, String);

/// Finds and starts the programs of a desk's native apps.
pub(crate) struct Programs {
    rules: NativeRules,
    /// The folder of the desk's manifest, if it is on this computer.
    desk: Option<PathBuf>,
}

impl Programs {
    pub(crate) fn new(rules: NativeRules, desk: &Url) -> Self {
        let manifest = desk.to_file_path().ok();
        let desk = manifest.and_then(|path| path.parent().map(Path::to_owned));
        Self { rules, desk }
    }

    /// Starts `native`, which joins the desk with its `pass` if it has one. Gives its job, and where its
    /// program is.
    pub(crate) fn start(
        &self,
        native: &Native,
        pass: Option<&Pass>,
    ) -> Result<(Job, String), NotStarted> {
        let program = self.find(native)?;
        let path = program.path().to_owned();
        let arguments = join_arguments(&native.arguments);
        match Job::start(&path, &arguments, &variables(pass)) {
            Ok(job) => Ok((job, path)),
            Err(error) => {
                let reason = refused_by_windows(error);
                let code = ErrorCode::Unavailable;
                Err(NotStarted { code, reason, path })
            }
        }
    }

    /// The program of `native`, if the desk may start it.
    pub(crate) fn find(&self, native: &Native) -> Result<HeldFile, NotStarted> {
        let not = |path: String, (code, reason): Why| NotStarted { code, reason, path };
        let listed = native.path.to_string();
        let may = self.rules.check_desk().map_err(|error| denied(&error));
        let named = may.and_then(|()| named(&native.path));
        let named = named.map_err(|why| not(listed, why))?;
        if !is_here(&named) {
            let why = denied(&ProgramRefusal::NoDrive);
            return Err(not(named.display().to_string(), why));
        }
        let program = HeldFile::open(&named)
            .map_err(|error| not(named.display().to_string(), cannot_open(&error, &named)))?;
        let is_own = matches!(native.path, NativePath::InDesk(_));
        match self.check(&program, is_own) {
            Ok(()) => Ok(program),
            Err(why) => Err(not(program.path().to_owned(), why)),
        }
    }

    /// Checks that the desk may start `program`, which `is_own` if the manifest has it in the desk's folder.
    fn check(&self, program: &HeldFile, is_own: bool) -> Result<(), Why> {
        let path = program.path();
        // A link may be of another name than the file.
        check_program(path).map_err(|error| denied(&error))?;
        if is_own && !self.is_in_desk(path) {
            return Err(denied(&"a link leads out of the desk's folder to it"));
        }
        let allowed = self.rules.check(path, || program.signer());
        allowed.map_err(|error| denied(&error))
    }

    /// Whether the file at `path`, its real path, is in the desk's folder.
    fn is_in_desk(&self, path: &str) -> bool {
        let folder = self.desk.as_deref().and_then(|it| it.canonicalize().ok());
        folder.is_some_and(|folder| inside(&folder, Path::new(path)).is_ok())
    }
}

/// Where the program at `path` of a manifest is on this computer.
fn named(path: &NativePath) -> Result<PathBuf, Why> {
    match path {
        NativePath::Absolute(path) => Ok(PathBuf::from(path)),
        NativePath::Below(folder, below) => Ok(Path::new(&folder_of(*folder)?).join(below)),
        NativePath::InDesk(url) => url.to_file_path().map_err(|()| not_there(url.as_str())),
        NativePath::Registered(name) => registered(name).ok_or_else(|| {
            let reason =
                format!("no program is registered as `{name}` for all users of this computer");
            (ErrorCode::NotFound, reason)
        }),
    }
}

/// Whether `path` is on a drive of this computer, as far as its letter tells. Opening a file of another
/// computer may take minutes to fail, while the desk's other apps wait.
fn is_here(path: &Path) -> bool {
    let drive = path.to_str().and_then(|path| path.get(..3));
    drive.is_some_and(|it| it.ends_with(r":\") && GetDriveType(Some(it)) != co::DRIVE::REMOTE)
}

/// Where `folder` is. Its variable may be another's in the environment, so Windows is asked.
fn folder_of(folder: WindowsFolder) -> Result<String, Why> {
    let id = match folder {
        WindowsFolder::ProgramFiles => co::KNOWNFOLDERID::ProgramFiles,
        WindowsFolder::ProgramFilesX86 => co::KNOWNFOLDERID::ProgramFilesX86,
        WindowsFolder::LocalAppData => co::KNOWNFOLDERID::LocalAppData,
    };
    SHGetKnownFolderPath(&id, co::KF::DEFAULT, None).map_err(|error| {
        (
            ErrorCode::NotFound,
            format!("Windows has no such folder: {error}"),
        )
    })
}

/// Where the installer of the program `name` says it is, for every user: what one user's programs may
/// write does not count.
fn registered(name: &str) -> Option<PathBuf> {
    let key = LOCAL_MACHINE.open(format!(r"{APP_PATHS}\{name}")).ok()?;
    let path = key.get_string("").ok()?;
    let path = ExpandEnvironmentStrings(&path).ok()?;
    Some(PathBuf::from(path.trim().trim_matches('"')))
}

fn denied(reason: &impl Display) -> Why {
    (ErrorCode::PermissionDenied, reason.to_string())
}

fn not_there(path: &str) -> Why {
    (
        ErrorCode::NotFound,
        format!("there is no program at `{path}`"),
    )
}

fn cannot_open(error: &io::Error, path: &Path) -> Why {
    if error.kind() == io::ErrorKind::NotFound {
        return not_there(&path.display().to_string());
    }
    let reason = if error.raw_os_error() == Some(IN_USE) {
        "another program is changing its file".to_owned()
    } else {
        format!("its file cannot be read: {error}")
    };
    (ErrorCode::Unavailable, reason)
}

/// Why Windows did not start a program, by its `error`.
fn refused_by_windows(error: SysError) -> String {
    if error.code == NEEDS_ADMINISTRATOR {
        return "it runs only as an administrator, and the desk starts nothing as one".to_owned();
    }
    let error = io::Error::from_raw_os_error(error.code.cast_signed());
    format!("Windows does not start it: {error}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_here_only_on_a_drive_of_this_computer() {
        assert!(is_here(&std::env::temp_dir()));
        for path in [r"\\server\tools\risk.exe", "risk.exe", "C:", ""] {
            assert!(!is_here(Path::new(path)), "{path}");
        }
    }
}
