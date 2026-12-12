//! `qordia-theme` compiled to WebAssembly for `@qordia/theme/engine`, so `qordia theme validate`
//! checks a theme as the runtime does, its strings with `qordia-strings`. Only strings and bytes
//! cross the boundary, so the same code runs in native tests.
#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use qordia_manifest::Issue;
use qordia_strings::catalogs_in;
use qordia_theme::{
    Layers, MemoryTheme, Mode, SystemLook, ThemeError, check, default_theme, load, resolve,
};
use serde::Serialize;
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

#[derive(Serialize)]
struct Resolved {
    tokens: BTreeMap<String, String>,
    declarations: String,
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
        let (errors, warnings) = match load(&self.files) {
            Ok(package) => {
                let mut report = check(&package);
                let strings = package.strings().map(|at| catalogs_in(&self.files, at));
                if let Some(Err(error)) = strings {
                    report.errors.extend_from_slice(error.issues());
                }
                (report.errors, report.warnings)
            }
            Err(error) => (error.issues().to_vec(), Vec::new()),
        };
        json(&Report {
            errors: errors.iter().map(Finding::from).collect(),
            warnings: warnings.iter().map(Finding::from).collect(),
        })
    }

    /// The theme over the default theme in the mode named `mode`, as JSON
    /// `{ "tokens", "declarations" }`: each token's CSS value by its path, and each as a custom
    /// property a line. `dark` says whether the system is dark, which high contrast follows when
    /// the theme has no tokens for it, and `reduced_motion` makes every time 0.
    ///
    /// # Errors
    ///
    /// The problems, as JSON, when `mode` names no mode or the theme does not load or resolve.
    pub fn resolve(&self, mode: &str, dark: bool, reduced_motion: bool) -> Result<String, String> {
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
        let resolved = self
            .resolved(mode, &look)
            .map_err(|error| problems(error.issues()))?;
        Ok(json(&Resolved {
            tokens: resolved.tokens(),
            declarations: resolved.declarations(),
        }))
    }
}

impl Theme {
    fn resolved(
        &self,
        mode: Mode,
        look: &SystemLook,
    ) -> Result<qordia_theme::Resolved, ThemeError> {
        let package = load(&self.files)?;
        let default = default_theme()?;
        let layers = Layers {
            package: Some(&package),
            ..Layers::new(&default)
        };
        resolve(&layers, mode, look)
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
