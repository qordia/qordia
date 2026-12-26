//! Themes (ADR 0014). A theme is a package of data: `qordia-theme.json`, a resolver document and
//! token files in the W3C design tokens format 2025.10, and images, fonts and sounds. [`load`]
//! reads one through its [`ThemeSource`], [`check`] finds what `qordia theme validate` reports of
//! one that loads, and [`resolve`] merges the desk's [`Layers`], which a running desk keeps as a [`ThemeStack`],
//! for the [`Mode`] shown, as the system's [`SystemLook`] asks.
//!
//! Every token of Qordia's contract (`schemas/theme-tokens.v1.json`) is in every resolved theme,
//! and reaches pages as a CSS custom property named by [`css_variable`].
//! [`stylesheet`] writes a theme as CSS for pages outside the desk.
//!
//! Domain crate: pure Rust with no I/O. Every walk of a token tree uses a bounded work-list.
#![forbid(unsafe_code)]

mod alias;
mod assets;
mod check;
mod color;
mod composite;
mod css;
mod error;
mod extend;
#[cfg(any(test, feature = "fakes"))]
pub mod fakes;
mod files;
mod header;
mod look;
mod matrix;
mod package;
mod resolve;
mod resolver;
mod source;
mod stack;
mod stylesheet;
mod tree;
mod value;

pub use assets::{Assets, Font};
pub use check::{Report, check};
pub use color::ink_on;
pub use css::{property as css_property, string as css_string, variable as css_variable};
pub use error::ThemeError;
pub use files::{check_files, check_package_json, is_data, list_package, open_package};
pub use header::{About, Header, check_header, strings_folder};
pub use look::{Mode, ModeChoice, SystemAppearance, SystemLook, backdrop, mode};
pub use package::{MANIFEST_FILE, ThemePackage, load};
pub use qordia_core::Srgb8;
pub use qordia_types::theme_v1::Backdrop;
pub use resolve::{Layers, Resolved, resolve};
pub use source::{Listed, MemoryTheme, SourceError, ThemeFile, ThemeFiles, ThemeSource};
pub use stack::{Face, ThemeStack};
pub use stylesheet::stylesheet;
pub use tree::TokenTree;

/// The default theme's files, built into the runtime: each file's text by its path.
pub const DEFAULT_FILES: [(&str, &str); 5] = [
    (MANIFEST_FILE, include_str!("../default/qordia-theme.json")),
    (
        "default.resolver.json",
        include_str!("../default/default.resolver.json"),
    ),
    (
        "tokens/base.tokens.json",
        include_str!("../default/tokens/base.tokens.json"),
    ),
    (
        "tokens/light.tokens.json",
        include_str!("../default/tokens/light.tokens.json"),
    ),
    (
        "tokens/dark.tokens.json",
        include_str!("../default/tokens/dark.tokens.json"),
    ),
];

/// The default theme, the lowest layer of every desk's theme, which fills every contract token.
///
/// # Errors
///
/// [`ThemeError`] if the built-in files do not load, which a test rules out.
pub fn default_theme() -> Result<ThemePackage, ThemeError> {
    load(&default_files())
}

/// The default theme's files, a start for a new theme.
#[must_use]
pub fn default_files() -> MemoryTheme {
    let mut files = MemoryTheme::default();
    for (path, text) in DEFAULT_FILES {
        files.insert(path, text.as_bytes());
    }
    files
}

/// Each of `issues` as `path: problem`, for tests.
#[cfg(test)]
fn lines(issues: &[qordia_manifest::Issue]) -> Vec<String> {
    let line = |issue: &qordia_manifest::Issue| format!("{}: {}", issue.path, issue.problem);
    issues.iter().map(line).collect()
}
