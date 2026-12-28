//! A module's manifest (`qordia-module.json`), parsed and checked.

use std::collections::BTreeSet;

use qordia_manifest::{
    Base, Issue, Issues, ManifestError, Permission, decode, for_modules_only, not_blank,
    window_size,
};
use qordia_types::module_manifest_v1::{self as record, ModuleManifest};
use qordia_windows::{Kind, Size, Style};
use semver::{Version, VersionReq};
use url::Url;

use crate::contributions::{self, Contributions};
use crate::id::ModuleId;
use crate::process::{self, Process};
use crate::slots;

/// The module manifest's schema, which fixes point to.
const SCHEMA: &str = "schemas/module-manifest.v1.json";

/// The name of a module's manifest, at the root of its folder.
pub const MANIFEST_FILE: &str = "qordia-module.json";

/// A checked module manifest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Module {
    /// Its id, unique on the desk.
    pub id: ModuleId,
    /// Its own version.
    pub version: Version,
    /// The runtime versions it works with (`engine`).
    pub engine: VersionReq,
    /// Its name for people.
    pub title: String,
    /// What it does, for people.
    pub description: Option<String>,
    /// The folder of its files, ending in `/`: a `file:` URL, or a network URL.
    pub folder: Url,
    /// What runs it.
    pub runs: Runs,
    /// The platform features it asks for. The desk may grant fewer.
    pub permissions: BTreeSet<Permission>,
    /// Its window, when it shows one.
    pub window: Option<Window>,
    /// What it adds to the desk.
    pub contributes: Contributions,
}

/// What runs a module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Runs {
    /// A web module's script, in its folder, which runs in a window of its own.
    Script(Url),
    /// An extension's program, which the runtime starts and which joins the desk over its bridge.
    Process(Process),
}

impl Module {
    /// Its script, if it is a web module.
    #[must_use]
    pub const fn script(&self) -> Option<&Url> {
        match &self.runs {
            Runs::Script(main) => Some(main),
            Runs::Process(_) => None,
        }
    }

    /// Its program, if it is an extension.
    #[must_use]
    pub const fn process(&self) -> Option<&Process> {
        match &self.runs {
            Runs::Process(process) => Some(process),
            Runs::Script(_) => None,
        }
    }
}

/// How a module's window looks. It starts hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    /// Initial size.
    pub size: Size,
    /// Whether people can resize it.
    pub resizable: bool,
    /// Whether it takes the keyboard when people click it.
    pub focusable: bool,
    /// Whether it shows the backdrop that a theme puts behind module windows.
    pub backdrop: bool,
    /// How it looks.
    pub style: Style,
}

/// Parses and checks a module manifest loaded from `location`, the URL of its
/// `qordia-module.json`: a `file:` URL or a network URL.
///
/// # Errors
///
/// [`ManifestError`] listing what is wrong, each with its JSON path and a fix.
pub fn parse(bytes: &[u8], location: &Url) -> Result<Module, ManifestError> {
    let record: ModuleManifest = decode(bytes, SCHEMA)?;
    let base = Base::new(location)?;
    let mut issues = Issues::default();
    let id = ModuleId::parse(&record.id)
        .map_err(|problem| Issue::new("id", problem, "use an id such as `acme.audit-log`"));
    let id = issues.keep(id);
    let version = Version::parse(&record.version).map_err(|error| {
        let problem = format!("`{}` is not a semantic version: {error}", record.version);
        Issue::new("version", problem, "use a version such as `1.0.0`")
    });
    let version = issues.keep(version);
    let engine = VersionReq::parse(&record.engine).map_err(|error| {
        let problem = format!("`{}` is not a range of versions: {error}", record.engine);
        Issue::new("engine", problem, "use a range such as `^0.4.0`")
    });
    let engine = issues.keep(engine);
    not_blank(
        &record.title,
        "title".to_owned(),
        "give the module a title for people",
        &mut issues,
    );
    let runs = runs(&record, &base, &mut issues);
    let window = record.window.as_ref().and_then(|w| window(w, &mut issues));
    let contributes = id
        .as_ref()
        .map(|id| contributions::check(record.contributes.as_ref(), id, &base, &mut issues));
    if let Some(contributes) = &contributes {
        slots::check(&record.permissions, contributes, &mut issues);
    }
    let module = match (id, version, engine, runs, contributes) {
        (Some(id), Some(version), Some(engine), Some(runs), Some(contributes)) => Some(Module {
            id,
            version,
            engine,
            title: record.title,
            description: record.description,
            folder: base.folder().clone(),
            runs,
            permissions: record.permissions.into_iter().collect(),
            window,
            contributes,
        }),
        _ => None,
    };
    issues.finish(module)
}

/// What runs the module: its script, `main`, or its program, `process`, but not both.
fn runs(record: &ModuleManifest, base: &Base, issues: &mut Issues) -> Option<Runs> {
    match (&record.main, &record.process) {
        (Some(main), None) => issues.keep(base.file(main, "main")).map(Runs::Script),
        (None, Some(program)) => {
            let leave_out = |field: &str, problem: &str| {
                let fix =
                    format!("leave `{field}` out, or make the module a web module with `main`");
                Issue::new(field, problem, fix)
            };
            if record.window.is_some() {
                issues.push(leave_out("window", "an extension has no window"));
            }
            if record.contributes.is_some() {
                issues.push(leave_out(
                    "contributes",
                    "an extension adds nothing else to the desk",
                ));
            }
            if let Some(permission) = record.permissions.iter().find(|p| for_modules_only(**p)) {
                let problem = format!("an extension has no page, so it cannot use `{permission}`");
                let fix = "ask only for permissions a program uses, or make the module a web module with `main`";
                issues.push(Issue::new("permissions", problem, fix));
            }
            process::check(program, base, issues).map(Runs::Process)
        }
        _ => {
            issues.push(Issue::new(
                "main",
                "the module gives both `main` and `process`, or neither",
                "give `main`, the script of a web module, or `process`, the program of an extension",
            ));
            None
        }
    }
}

fn window(record: &record::ModuleWindow, issues: &mut Issues) -> Option<Window> {
    let size = window_size(Kind::Module, record.width, record.height, "window");
    let size = issues.keep(size)?;
    Some(Window {
        size,
        resizable: record.resizable.unwrap_or(true),
        focusable: record.focusable.unwrap_or(true),
        backdrop: record.backdrop.unwrap_or(true),
        style: Style {
            frame: record.frame.unwrap_or(Style::NORMAL.frame),
            always_on_top: record.always_on_top.unwrap_or(Style::NORMAL.always_on_top),
            taskbar: record.taskbar.unwrap_or(Style::NORMAL.taskbar),
        },
    })
}
