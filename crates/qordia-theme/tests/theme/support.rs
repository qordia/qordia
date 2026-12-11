//! Themes for tests: the default theme's files, changed as each test needs.

use std::sync::LazyLock;

use qordia_manifest::Issue;
use qordia_theme::{
    Layers, MemoryTheme, Mode, Resolved, SystemLook, ThemeError, ThemeFile, ThemePackage,
    ThemeSource, TokenTree, default_files, default_theme, load, resolve,
};
use serde_json::Value;

/// A theme's files.
#[derive(Clone, Debug)]
pub(crate) struct Files(MemoryTheme);

impl Files {
    /// The default theme's files.
    pub(crate) fn default_theme() -> Self {
        Self(default_files())
    }

    /// Adds or replaces a file.
    pub(crate) fn set(mut self, path: &str, bytes: impl Into<Vec<u8>>) -> Self {
        self.0.insert(ThemeFile::parse(path).unwrap(), bytes);
        self
    }

    /// The bytes of a file.
    pub(crate) fn bytes(&self, path: &str) -> Option<Vec<u8>> {
        self.0
            .read(&ThemeFile::parse(path).unwrap(), usize::MAX)
            .ok()
    }

    /// Changes the JSON of a file.
    pub(crate) fn edit(self, path: &str, change: impl FnOnce(&mut Value)) -> Self {
        let bytes = self.bytes(path).unwrap_or_default();
        let mut json: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        change(&mut json);
        self.set(path, serde_json::to_vec(&json).unwrap())
    }

    pub(crate) fn load(&self) -> Result<ThemePackage, ThemeError> {
        load(&self.0)
    }

    /// The problems loading finds, each as `path: problem`.
    pub(crate) fn problems(&self) -> Vec<String> {
        lines(self.load().unwrap_err().issues())
    }
}

/// The default theme, loaded once for every test.
static DEFAULT: LazyLock<ThemePackage> = LazyLock::new(|| default_theme().unwrap());

/// Resolves `package`, `desk` and `team` over the default theme.
pub(crate) fn over_default(
    package: Option<&ThemePackage>,
    desk: Option<&TokenTree>,
    team: Option<&TokenTree>,
    mode: Mode,
    look: &SystemLook,
) -> Result<Resolved, ThemeError> {
    resolve(
        &Layers {
            default: &DEFAULT,
            package,
            desk,
            team,
        },
        mode,
        look,
    )
}

/// Each issue as `path: problem`.
pub(crate) fn lines(issues: &[Issue]) -> Vec<String> {
    issues
        .iter()
        .map(|issue| format!("{}: {}", issue.path, issue.problem))
        .collect()
}

/// Asserts that `problems` has a line that contains `part`.
#[track_caller]
pub(crate) fn has(problems: &[String], part: &str) {
    assert!(
        problems.iter().any(|p| p.contains(part)),
        "`{part}` not in {problems:#?}"
    );
}

/// A token tree from JSON.
pub(crate) fn tree(document: &Value) -> TokenTree {
    TokenTree::parse(document, "theme.overrides").unwrap()
}

/// An opaque sRGB colour token's value.
pub(crate) fn rgb(red: u8, green: u8, blue: u8) -> Value {
    let channel = |c: u8| f64::from(c) / 255.0;
    serde_json::json!({ "colorSpace": "srgb", "components": [channel(red), channel(green), channel(blue)] })
}
