//! Apps of `type` `native`: where the program of each is, and how the desk runs it. Nothing here looks
//! at the computer, so whether the program is there, and whether policy lets it start, comes later.

use core::fmt;
use std::collections::BTreeMap;

use qordia_core::Limit;
use qordia_types::manifest_v1::{self as record, AppNative, NativeInstances};
use serde_json::{Map, Value};
use url::Url;

use crate::arguments::{join_arguments, split_arguments};
use crate::check::{key_path, short_name, within};
use crate::error::{Issue, Issues};
use crate::intents::{CONTEXT_FIX, handled};
use crate::location::Base;
use crate::place::{is_file_here, is_plain_name};
use crate::placeholders::{Template, Unfilled};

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
    /// How it gets a context.
    pub takes: Takes,
}

/// How a native app gets a context.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Takes {
    /// Not at all.
    Nothing,
    /// As it speaks FDC3 over the desk's local bridge.
    Fdc3,
    /// As arguments that it starts with, for each type of context that it takes.
    Arguments(BTreeMap<String, Vec<Template>>),
}

impl Native {
    /// Whether the program joins the desk over its local bridge.
    #[must_use]
    pub const fn speaks_fdc3(&self) -> bool {
        matches!(self.takes, Takes::Fdc3)
    }

    /// The same program, with the arguments it has for `context` after its own. It takes no other.
    ///
    /// # Errors
    ///
    /// [`Unfilled`] when it takes no context of this type, or what is in `context` may not fill them.
    pub fn given(&self, context: &Map<String, Value>) -> Result<Self, Unfilled> {
        let mut arguments = self.arguments.clone();
        for template in self.templates(context)? {
            arguments.push(template.fill(context)?);
        }
        let count = Limit::NativeArguments.check(arguments.len());
        let length = join_arguments(&arguments).len();
        let length = Limit::NativeArgumentsBytes.check(length);
        count.and(length).map_err(|_| Unfilled::TooMuch)?;
        Ok(Self {
            path: self.path.clone(),
            arguments,
            takes: Takes::Nothing,
            ..*self
        })
    }

    /// Each argument that [`Self::given`] adds for `context`, after the entry of the manifest that
    /// makes it.
    ///
    /// # Errors
    ///
    /// As [`Self::given`].
    pub fn filled(&self, context: &Map<String, Value>) -> Result<Vec<(String, String)>, Unfilled> {
        let entries = self.templates(context)?.iter();
        let entries = entries.map(|template| template.entry.clone());
        // They come after its own.
        let given = self.given(context)?.arguments.into_iter();
        Ok(entries.zip(given.skip(self.arguments.len())).collect())
    }

    fn templates(&self, context: &Map<String, Value>) -> Result<&[Template], Unfilled> {
        let Takes::Arguments(by_type) = &self.takes else {
            return Err(Unfilled::Type);
        };
        let of_type = context.get("type").and_then(Value::as_str);
        let templates = of_type.and_then(|it| by_type.get(it));
        templates.map(Vec::as_slice).ok_or(Unfilled::Type)
    }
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
    let none = AppNative::default();
    let runs = record.native.as_ref().unwrap_or(&none);
    let takes = takes(runs, at, issues);
    if let Some(takes) = takes.as_ref().filter(|it| **it != Takes::Fdc3) {
        check_interop(record, takes, at, issues);
    }
    Some(Native {
        path: path?,
        arguments: arguments?,
        one: runs.instances == Some(NativeInstances::One),
        closes_with_desk: runs.close_with_desk == Some(true),
        takes: takes?,
    })
}

/// How the app whose `native` is `runs` gets a context.
fn takes(runs: &AppNative, at: &impl Fn(&str) -> String, issues: &mut Issues) -> Option<Takes> {
    let path = at("native.contexts");
    if runs.fdc3 == Some(true) {
        if !runs.contexts.is_empty() {
            let problem = "a program that speaks FDC3 gets contexts over the bridge";
            let fix = "remove it, or `fdc3` if the program takes arguments";
            issues.push(Issue::new(path, problem, fix));
        }
        return Some(Takes::Fdc3);
    }
    if runs.contexts.is_empty() {
        return Some(Takes::Nothing);
    }
    let limit = Limit::NativeContexts;
    let fix = format!("list at most {} types of context", limit.max());
    if !within(&path, runs.contexts.len(), limit, &fix, issues) {
        return None;
    }
    let mut by_type = BTreeMap::new();
    for (of_type, entries) in &runs.contexts {
        let at = key_path(&path, of_type);
        short_name(of_type, &at, CONTEXT_FIX, issues);
        by_type.insert(of_type.clone(), templates(entries, &at, issues));
    }
    Some(Takes::Arguments(by_type))
}

/// The arguments that `entries`, found at `path`, are, without those it reports.
fn templates(entries: &[String], path: &str, issues: &mut Issues) -> Vec<Template> {
    let limit = Limit::NativeArguments;
    let fix = format!("give at most {} arguments", limit.max());
    if !within(path, entries.len(), limit, &fix, issues) {
        return Vec::new();
    }
    let read = entries.iter().enumerate().filter_map(|(i, entry)| {
        let template = Template::read(entry).map_err(|error| {
            let fix = "write a value of the context as `{id.ticker}`, and a brace as `{{` or `}}`";
            Issue::new(format!("{path}[{i}]"), error.to_string(), fix)
        });
        issues.keep(template)
    });
    read.collect()
}

/// Reports what `record`, a native app that speaks no FDC3 and gets contexts as `takes` says, lists of
/// that and cannot do.
fn check_interop(
    record: &record::App,
    takes: &Takes,
    at: &impl Fn(&str) -> String,
    issues: &mut Issues,
) {
    const SPEAKS: &str = "add `\"fdc3\": true` to its `native` if the program speaks FDC3";
    let intents = at("interop.intents.listensFor");
    for (intent, handler) in handled(record).into_iter().flatten() {
        let path = key_path(&intents, intent);
        let Takes::Arguments(by_type) = takes else {
            let problem = "the desk has no way to give this program an intent";
            let fix = format!("{SPEAKS}, or say in `native.contexts` how it gets a context");
            issues.push(Issue::new(path, problem, fix));
            continue;
        };
        if handler.contexts.is_empty() {
            let problem = "the program starts with a context, and this intent lists none";
            let fix =
                "list the types it takes, such as `fdc3.instrument`, or `fdc3.nothing` for none";
            issues.push(Issue::new(format!("{path}.contexts"), problem, fix));
        }
        for (j, of_type) in handler.contexts.iter().enumerate() {
            if !by_type.contains_key(of_type) {
                let problem = format!("`native.contexts` does not say how it gets a `{of_type}`");
                let fix = "add its arguments there, or remove it here";
                issues.push(Issue::new(format!("{path}.contexts[{j}]"), problem, fix));
            }
        }
        if handler.result_type.is_some() {
            let problem = "a program that does not speak FDC3 gives no result";
            issues.push(Issue::new(format!("{path}.resultType"), problem, SPEAKS));
        }
    }
    check_channels(record, at, issues);
}

/// Reports the channels that `record`, an app that does not speak FDC3, says it listens on.
fn check_channels(record: &record::App, at: &impl Fn(&str) -> String, issues: &mut Issues) {
    let Some(interop) = &record.interop else {
        return;
    };
    let user = interop.user_channels.iter();
    let user = user.map(|it| (at("interop.userChannels.listensFor"), &it.listens_for));
    let app = interop.app_channels.iter().enumerate();
    let app = app.map(|(i, it)| {
        let path = at(&format!("interop.appChannels[{i}].listensFor"));
        (path, &it.listens_for)
    });
    for (path, listens_for) in user.chain(app) {
        if !listens_for.is_empty() {
            let problem = "a program that does not speak FDC3 is on no channel";
            let fix = "remove it, or add `\"fdc3\": true` to its `native` if it does";
            issues.push(Issue::new(path, problem, fix));
        }
    }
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
