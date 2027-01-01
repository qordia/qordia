//! Apps of `type` `native`: where the program of each is, and how the desk runs it. Nothing here looks
//! at the computer, so whether the program is there, and whether policy lets it start, comes later.

use core::fmt;

use qordia_core::Limit;
use qordia_types::manifest_v1::{self as record, NativeInstances};
use url::Url;

use crate::arguments::split_arguments;
use crate::check::within;
use crate::error::{Issue, Issues};
use crate::location::Base;
use crate::place::{is_file_here, is_plain_name};

const PATH_FIX: &str = "give an absolute path, such as `C:\\\\Tools\\\\risk.exe` or \
    `%ProgramFiles%\\\\Acme\\\\risk.exe`, a path in the desk's folder, such as `./tools/risk.exe`, or \
    the name alone of a program that its installer registered, such as `excel.exe`";
const EXE: &str = ".exe";
/// Windows' own programs that people use to run a script or a command given as an argument. Others do
/// too, so this keeps an author from a mistake, and only policy keeps a desk from a program.
const SHELLS: [&str; 14] = [
    "bash",
    "cmd",
    "conhost",
    "cscript",
    "forfiles",
    "mshta",
    "powershell",
    "powershell_ise",
    "pwsh",
    "regsvr32",
    "rundll32",
    "wscript",
    "wsl",
    "wt",
];

/// The program of a native app, and how the desk runs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Native {
    /// Where it is.
    pub path: NativePath,
    /// What it starts with.
    pub arguments: Vec<String>,
    /// Whether the desk runs one at a time: opening it again brings that one to the front.
    pub one: bool,
    /// Whether it ends with the desk.
    pub closes_with_desk: bool,
}

/// Where the program of a native app is. It displays as a manifest names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NativePath {
    /// At this absolute path, on a drive.
    Absolute(String),
    /// At this path below one of Windows' folders.
    Below(WindowsFolder, String),
    /// In the folder of the desk's manifest: a `file:` URL.
    InDesk(Url),
    /// Where the program of this name registered itself, for every user of the computer.
    Registered(String),
}

/// A folder of Windows that a native app's path may start with, as a variable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowsFolder {
    /// `%ProgramFiles%`.
    ProgramFiles,
    /// `%ProgramFiles(x86)%`.
    ProgramFilesX86,
    /// `%LocalAppData%`.
    LocalAppData,
}

impl WindowsFolder {
    const ALL: [Self; 3] = [
        Self::ProgramFiles,
        Self::ProgramFilesX86,
        Self::LocalAppData,
    ];

    /// The name of its variable.
    const fn name(self) -> &'static str {
        match self {
            Self::ProgramFiles => "ProgramFiles",
            Self::ProgramFilesX86 => "ProgramFiles(x86)",
            Self::LocalAppData => "LocalAppData",
        }
    }
}

impl fmt::Display for NativePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Absolute(path) | Self::Registered(path) => f.write_str(path),
            Self::Below(folder, path) => write!(f, "%{}%\\{path}", folder.name()),
            Self::InDesk(url) => write!(f, "{url}"),
        }
    }
}

/// Why the desk starts no program of a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ProgramRefusal {
    /// It is on another computer, or its path is not a full one.
    #[error("it has no full path on a drive of this computer")]
    NoDrive,
    /// It is not an `.exe`.
    #[error("the desk starts an `.exe` only, and no script or shortcut")]
    NotExe,
    /// It runs scripts and commands.
    #[error("it runs scripts and commands, and the desk starts nothing through a shell")]
    Shell,
}

/// Checks that the desk may start the program at `path`: a full path on a drive of this computer, of an
/// `.exe` that is none of Windows' shells and hosts of scripts.
///
/// # Errors
///
/// [`ProgramRefusal`] for any other.
pub fn check_program(path: &str) -> Result<(), ProgramRefusal> {
    if !is_drive_path(path) {
        return Err(ProgramRefusal::NoDrive);
    }
    check_name(path)
}

/// Checks that the desk may start a program whose `path`, or name alone, ends as `path` does.
fn check_name(path: &str) -> Result<(), ProgramRefusal> {
    let name = path.rsplit('\\').next().unwrap_or(path);
    let name = name.to_ascii_lowercase();
    let stem = name.strip_suffix(EXE).ok_or(ProgramRefusal::NotExe)?;
    if SHELLS.contains(&stem) {
        return Err(ProgramRefusal::Shell);
    }
    Ok(())
}

/// The program of `record`, an app of `type` `native`, once its `details` and its `native` are checked.
pub(crate) fn native(
    record: &record::App,
    base: &Base,
    at: &impl Fn(&str) -> String,
    issues: &mut Issues,
) -> Option<Native> {
    let line = record.details.arguments.as_deref().unwrap_or_default();
    let arguments = split_arguments(line).map_err(|error| {
        let fix = "give one line, with `\\\"` around an argument that has spaces";
        Issue::new(at("details.arguments"), error.to_string(), fix)
    });
    let arguments = issues.keep(arguments);
    let Some(path) = &record.details.path else {
        let problem = "a native app needs the `path` of its program";
        issues.push(Issue::new(at("details"), problem, PATH_FIX));
        return None;
    };
    let at_path = at("details.path");
    let fits = within(
        &at_path,
        path.len(),
        Limit::NativePathBytes,
        PATH_FIX,
        issues,
    );
    let path = fits.then(|| issues.keep(path_of(path, base, &at_path)))?;
    let runs = record.native.clone().unwrap_or_default();
    Some(Native {
        path: path?,
        arguments: arguments?,
        one: runs.instances == Some(NativeInstances::One),
        closes_with_desk: runs.close_with_desk == Some(true),
    })
}

/// Where `raw`, found at `path`, says a program is.
fn path_of(raw: &str, base: &Base, path: &str) -> Result<NativePath, Issue> {
    let refused = |problem: String| Issue::new(path, problem, PATH_FIX);
    let slashed = raw.replace('/', "\\");
    check_name(&slashed).map_err(|error| refused(format!("`{raw}` cannot start: {error}")))?;
    if slashed.starts_with('\\') {
        let problem = format!("`{raw}` is a network path, or is on no drive");
        return Err(refused(problem));
    }
    let not_plain = || refused(format!("`{raw}` is not a plain path of a file"));
    if let Some((variable, below)) = slashed.strip_prefix('%').and_then(|it| it.split_once('%')) {
        let mut folders = WindowsFolder::ALL.into_iter();
        let folder = folders.find(|it| it.name().eq_ignore_ascii_case(variable));
        let folder = folder.ok_or_else(|| {
            refused(format!(
                "a path cannot start with the variable `%{variable}%`"
            ))
        })?;
        let below = below.strip_prefix('\\').filter(|it| is_plain(it));
        return Ok(NativePath::Below(
            folder,
            below.ok_or_else(not_plain)?.to_owned(),
        ));
    }
    if slashed.contains(':') {
        if !is_drive_path(&slashed) {
            return Err(not_plain());
        }
        return Ok(NativePath::Absolute(slashed));
    }
    if !slashed.contains('\\') {
        if !is_plain_name(&slashed) {
            return Err(not_plain());
        }
        return Ok(NativePath::Registered(slashed));
    }
    in_desk(&slashed, base, path)
}

/// The program at `slashed` in the folder of the desk's manifest, which only a desk from a file on this
/// computer has: one from a share is from the network.
fn in_desk(slashed: &str, base: &Base, path: &str) -> Result<NativePath, Issue> {
    let mut url = base.folder().clone();
    if !is_file_here(&url) {
        let problem = "a desk from the network has no programs in its folder";
        let fix = "give the absolute path, or the registered name, of a program that is installed";
        return Err(Issue::new(path, problem, fix));
    }
    let below = slashed.strip_prefix(".\\").unwrap_or(slashed);
    if !is_plain(below) {
        let problem = format!("`{slashed}` is not a plain path in the desk's folder");
        return Err(Issue::new(path, problem, PATH_FIX));
    }
    // Part by part, as a `%` in a file's name is one, and not the start of an encoded character.
    if let Ok(mut parts) = url.path_segments_mut() {
        parts.pop_if_empty().extend(below.split('\\'));
    }
    Ok(NativePath::InDesk(url))
}

/// Whether `path` is of a file on a drive, such as `C:\Tools\risk.exe`, and each part below that is a
/// plain name.
fn is_drive_path(path: &str) -> bool {
    path.split_once(":\\").is_some_and(|(drive, below)| {
        let letter = drive.len() == 1 && drive.starts_with(|c: char| c.is_ascii_alphabetic());
        letter && is_plain(below)
    })
}

/// Whether each part of `path`, below a drive or a folder, is a plain name.
fn is_plain(path: &str) -> bool {
    path.split('\\').all(is_plain_name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::location::testing::{base, local};

    fn read(raw: &str) -> Result<NativePath, Issue> {
        path_of(raw, &local(), "p")
    }

    #[test]
    fn a_program_is_at_a_path_in_the_desk_or_registered() {
        let absolute = |path: &str| NativePath::Absolute(path.to_owned());
        assert_eq!(
            read(r"C:\Tools\Risk.exe"),
            Ok(absolute(r"C:\Tools\Risk.exe"))
        );
        assert_eq!(
            read("d:/tools/risk.EXE"),
            Ok(absolute(r"d:\tools\risk.EXE"))
        );
        for (raw, folder) in [
            (r"%ProgramFiles%\Acme\a.exe", WindowsFolder::ProgramFiles),
            (
                r"%programfiles(X86)%\Acme\a.exe",
                WindowsFolder::ProgramFilesX86,
            ),
            ("%LocalAppData%/Acme/a.exe", WindowsFolder::LocalAppData),
        ] {
            let below = NativePath::Below(folder, r"Acme\a.exe".to_owned());
            assert_eq!(read(raw), Ok(below), "{raw}");
        }
        let shown = read(r"%programfiles(X86)%\Acme\a.exe").unwrap().to_string();
        assert_eq!(shown, r"%ProgramFiles(x86)%\Acme\a.exe");
        let excel = NativePath::Registered("excel.exe".to_owned());
        assert_eq!(read("excel.exe"), Ok(excel));
        let tool = Url::parse("file:///C:/desk/tools/risk.exe").unwrap();
        for raw in ["./tools/risk.exe", r"tools\risk.exe"] {
            assert_eq!(read(raw), Ok(NativePath::InDesk(tool.clone())), "{raw}");
        }
        let NativePath::InDesk(odd) = read("./a b/%63md.exe").unwrap() else {
            panic!("it is in the desk's folder");
        };
        assert_eq!(odd.path(), "/C:/desk/a%20b/%2563md.exe");
    }

    #[test]
    fn anything_else_is_refused() {
        for (raw, problem) in [
            ("tools/run.cmd", "`.exe` only"),
            (r"C:\Tools\run.ps1", "`.exe` only"),
            ("risk", "`.exe` only"),
            (r"C:\Tools\risk.exe ", "`.exe` only"),
            (r"C:\Tools\risk.exe.", "`.exe` only"),
            (r"C:\Windows\System32\CMD.exe", "shell"),
            ("PowerShell.exe", "shell"),
            (r"\\server\share\risk.exe", "network path"),
            ("//server/share/risk.exe", "network path"),
            (r"\\?\C:\Tools\risk.exe", "network path"),
            (r"\Tools\risk.exe", "network path"),
            (r"%Path%\risk.exe", "variable `%Path%`"),
            (r"%ProgramFiles%risk.exe", "plain path"),
            (r"%ProgramFiles%\..\Users\risk.exe", "plain path"),
            (r"C:risk.exe", "plain path"),
            (r"C:\Tools\..\risk.exe", "plain path"),
            (r"C:\Tools\a.txt:risk.exe", "plain path"),
            (r"C:\%Tools\ri?sk.exe", "plain path"),
            ("https://acme.example/risk.exe", "plain path"),
            ("../risk.exe", "plain path in the desk's folder"),
            ("./tools/../../risk.exe", "plain path in the desk's folder"),
            ("./tools/run.cmd:a.exe", "plain path"),
            ("./tools/cm\td.exe", "plain path in the desk's folder"),
        ] {
            let issue = read(raw).unwrap_err();
            assert!(issue.problem.contains(problem), "{raw}: {}", issue.problem);
            assert_eq!(issue.path, "p");
        }
    }

    #[test]
    fn a_desk_from_the_network_has_no_programs_of_its_own() {
        for desk in [
            "https://desks.acme.example/q.json",
            "file://server/desks/q.json",
        ] {
            let desk = base(desk);
            let own = path_of("./tools/risk.exe", &desk, "p").unwrap_err();
            let from_network = own.problem.contains("a desk from the network");
            assert!(from_network, "{}", own.problem);
            assert!(path_of("excel.exe", &desk, "p").is_ok());
        }
    }
}
