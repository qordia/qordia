//! `qordia-theme` compiled to WebAssembly for `@qordia/theme/engine`, so `qordia theme validate`
//! checks a theme as the runtime does, its strings with `qordia-strings`. Only strings and bytes
//! cross the boundary, besides a folder Node reads, so all but that folder runs in native tests.
#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use qordia_manifest::{Integrity, Issue, Issues, utf8_text};
use qordia_modules::tgz_files;
use qordia_strings::catalogs_in;
use qordia_theme::{
    DEFAULT_FILES, Layers, Listed, MemoryTheme, Mode, SourceError, SystemLook, ThemeError,
    ThemeFile, ThemeSource, check, check_package_json, default_theme, load, resolve,
};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::wasm_bindgen;

/// A theme package's files.
#[wasm_bindgen]
#[derive(Default)]
pub struct Theme {
    files: MemoryTheme,
}

#[derive(Serialize)]
struct Report<'a> {
    errors: Vec<Finding<'a>>,
    warnings: Vec<Finding<'a>>,
    /// What the `package.json` of a `.tgz` names.
    #[serde(flatten)]
    named: Named,
}

impl<'a> Report<'a> {
    fn of(errors: &'a [Issue], warnings: &'a [Issue]) -> Self {
        Self {
            errors: errors.iter().map(Finding::from).collect(),
            warnings: warnings.iter().map(Finding::from).collect(),
            named: Named::default(),
        }
    }
}

/// The name and version a `package.json` gives, as far as each is a string.
#[derive(Default, Deserialize, Serialize)]
struct Named {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<String>,
}

#[derive(Serialize)]
struct Finding<'a> {
    path: &'a str,
    problem: &'a str,
    fix: &'a str,
}

impl<'a> From<&'a Issue> for Finding<'a> {
    fn from(issue: &'a Issue) -> Self {
        Self {
            path: &issue.path,
            problem: &issue.problem,
            fix: &issue.fix,
        }
    }
}

#[wasm_bindgen]
extern "C" {
    /// A theme's folder on this computer, which `@qordia/theme/engine` reads with Node's file
    /// system as the runtime reads a theme's folder.
    pub type Folder;

    /// JSON: `[{ "path", "bytes" }]` of every file below the folder, `null` past `max` files and
    /// folders, or why a folder cannot be listed, as a string.
    #[wasm_bindgen(method, js_name = list)]
    fn list_files(this: &Folder, max: usize) -> String;

    /// Up to `max + 1` bytes of the file at `path`, or nothing when it is not a file of the folder.
    #[wasm_bindgen(method, js_name = read)]
    fn read_file(this: &Folder, path: &str, max: usize) -> Option<Vec<u8>>;
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Listing {
    Files(Vec<Entry>),
    Unreadable(String),
    TooLarge,
}

#[derive(Deserialize)]
struct Entry {
    path: String,
    bytes: u64,
}

impl ThemeSource for Folder {
    fn list(&self, max: usize) -> Result<Vec<Listed>, SourceError> {
        let listing = serde_json::from_str(&self.list_files(max));
        let entries = match listing.map_err(|error| SourceError::Unreadable(error.to_string()))? {
            Listing::Files(entries) => entries,
            Listing::Unreadable(why) => return Err(SourceError::Unreadable(why)),
            Listing::TooLarge => return Err(SourceError::TooLarge),
        };
        let listed = entries
            .into_iter()
            .map(|Entry { path, bytes }| Listed { path, bytes });
        Ok(listed.collect())
    }

    fn read(&self, file: &ThemeFile, max: usize) -> Result<Vec<u8>, SourceError> {
        let bytes = self
            .read_file(file.as_str(), max)
            .ok_or(SourceError::Missing)?;
        if bytes.len() > max {
            return Err(SourceError::TooLarge);
        }
        Ok(bytes)
    }
}

/// What `qordia theme validate` reports of the theme in `folder`, as [`Theme::validate`] does,
/// reading only the files the check needs, as the runtime does.
#[wasm_bindgen(js_name = validateFolder)]
#[must_use]
pub fn validate_folder(folder: &Folder) -> String {
    report(folder)
}

/// Checks the theme in the `.tgz` `bytes`, as npm packs it, as the runtime checks a theme pinned to
/// it by `integrity`: that it is the one pinned, holds only files and folders inside it, and makes
/// a theme. Gives the JSON of a report, with the `name` and `version` its `package.json` gives.
#[wasm_bindgen(js_name = validateTarball)]
#[must_use]
pub fn validate_tarball(bytes: &[u8], integrity: &str) -> String {
    let refused = |problem: String, fix: &str| {
        let issue = Issue::new(".", problem, fix);
        json(&Report::of(std::slice::from_ref(&issue), &[]))
    };
    if !Integrity::parse(integrity).is_some_and(|pin| pin.matches(bytes)) {
        let problem = format!("it is not the .tgz the integrity {integrity} pins");
        return refused(problem, "pack the package the registry lists");
    }
    let files = match tgz_files(bytes) {
        Ok(files) => files,
        Err(problem) => return refused(problem, "pack the theme with `npm pack`"),
    };
    let named = files
        .iter()
        .find(|(path, _)| path == "package.json")
        .and_then(|(_, bytes)| serde_json::from_str(utf8_text(bytes).ok()?).ok())
        .unwrap_or_default();
    let mut theme = MemoryTheme::default();
    for (path, bytes) in files {
        theme.insert(path, bytes);
    }
    let (errors, warnings) = findings(&theme);
    json(&Report {
        named,
        ..Report::of(&errors, &warnings)
    })
}

/// What the runtime refuses in a theme's `package.json` holding `bytes`, as the JSON of a report.
/// `qordia add theme` checks with it what the registry says of a package, which npm installs by.
#[wasm_bindgen(js_name = checkPackageJson)]
#[must_use]
pub fn check_package(bytes: &[u8]) -> String {
    let mut issues = Issues::default();
    check_package_json(bytes, &mut issues);
    json(&Report::of(&issues.into_vec(), &[]))
}

/// The files of Qordia's default theme, built into the runtime, as JSON: each file's text by its
/// path. `qordia theme new` starts a theme from them.
#[wasm_bindgen(js_name = defaultFiles)]
#[must_use]
pub fn default_texts() -> String {
    json(&BTreeMap::from(DEFAULT_FILES))
}

#[derive(Serialize)]
struct Resolved {
    tokens: BTreeMap<String, String>,
    variables: BTreeMap<String, String>,
    declarations: String,
}

/// The theme in the folder `folder` over the default theme, as [`Theme::resolve`] gives it, reading
/// the folder as the runtime reads a theme's.
///
/// # Errors
///
/// The problems, as JSON, when `mode` names no mode or the theme does not load or resolve.
#[wasm_bindgen(js_name = resolveFolder)]
pub fn resolve_folder(
    folder: &Folder,
    mode: &str,
    dark: bool,
    reduced_motion: bool,
) -> Result<String, String> {
    resolve_in(folder, mode, dark, reduced_motion)
}

#[wasm_bindgen]
impl Theme {
    /// A theme with no files yet.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds the file at `path`, relative to `qordia-theme.json` with `/` between folders.
    pub fn add(&mut self, path: &str, bytes: &[u8]) {
        self.files.insert(path, bytes);
    }

    /// What `qordia theme validate` reports, as JSON `{ "errors": [...], "warnings": [...] }` of
    /// `{ "path", "problem", "fix" }` each: what loading the theme finds, or when it loads, what
    /// checking it and its strings finds.
    #[must_use]
    pub fn validate(&self) -> String {
        report(&self.files)
    }

    /// The theme over the default theme in the mode named `mode`, as JSON
    /// `{ "tokens", "variables", "declarations" }`: each token's CSS value by its path, then by
    /// its custom property, and each as a custom property a line. `dark` says whether the system
    /// is dark, which high contrast follows when the theme has no tokens for it, and
    /// `reduced_motion` makes every time 0.
    ///
    /// # Errors
    ///
    /// The problems, as JSON, when `mode` names no mode or the theme does not load or resolve.
    pub fn resolve(&self, mode: &str, dark: bool, reduced_motion: bool) -> Result<String, String> {
        resolve_in(&self.files, mode, dark, reduced_motion)
    }
}

/// The theme `files` hold over the default theme, as [`Theme::resolve`] gives it.
fn resolve_in(
    files: &dyn ThemeSource,
    mode: &str,
    dark: bool,
    reduced_motion: bool,
) -> Result<String, String> {
    let Some(mode) = Mode::parse(mode) else {
        let fix = format!("give one of {}", Mode::ALL.map(Mode::name).join(", "));
        let issue = Issue::new("mode", format!("`{mode}` is not a mode"), fix);
        return Err(problems(&[issue]));
    };
    let look = SystemLook {
        dark,
        reduced_motion,
        ..SystemLook::default()
    };
    let resolved = resolved(files, mode, &look).map_err(|error| problems(error.issues()))?;
    Ok(json(&Resolved {
        tokens: resolved.tokens(),
        variables: resolved.variables(),
        declarations: resolved.declarations(),
    }))
}

fn resolved(
    files: &dyn ThemeSource,
    mode: Mode,
    look: &SystemLook,
) -> Result<qordia_theme::Resolved, ThemeError> {
    let package = load(files)?;
    let default = default_theme()?;
    let layers = Layers {
        package: Some(&package),
        ..Layers::new(&default)
    };
    resolve(&layers, mode, look)
}

/// What loading the theme `files` hold finds, or when it loads, what checking it and its strings
/// finds, as JSON.
fn report(files: &dyn ThemeSource) -> String {
    let (errors, warnings) = findings(files);
    json(&Report::of(&errors, &warnings))
}

/// The errors and the warnings loading the theme `files` hold finds, or when it loads, checking it
/// and its strings.
fn findings(files: &dyn ThemeSource) -> (Vec<Issue>, Vec<Issue>) {
    match load(files) {
        Ok(package) => {
            let mut report = check(&package);
            let strings = package.strings().map(|at| catalogs_in(files, at));
            if let Some(Err(error)) = strings {
                report.errors.extend_from_slice(error.issues());
            }
            (report.errors, report.warnings)
        }
        Err(error) => (error.issues().to_vec(), Vec::new()),
    }
}

fn problems(issues: &[Issue]) -> String {
    json(&issues.iter().map(Finding::from).collect::<Vec<_>>())
}

/// `value` as JSON. These types always serialize: their keys are strings.
fn json(value: &impl Serialize) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

#[cfg(test)]
mod tests;
