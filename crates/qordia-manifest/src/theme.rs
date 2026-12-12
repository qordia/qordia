//! The desk's theme: where its package comes from, the mode it shows and the tokens over it.

use qordia_types::manifest_v1::{self as record, ModeChoice};
use serde_json::{Map, Value};

use crate::error::{Issue, Issues};
use crate::location::Base;
use crate::model::ModuleSource;
use crate::modules::entry_source;

/// The desk's theme, as its manifest gives it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeskTheme {
    /// Where the theme package comes from, a package, a folder of this computer or a pinned
    /// `.tgz`; none for Qordia's default theme.
    pub source: Option<ModuleSource>,
    /// The mode the desk shows unless the team or the user picks another; none leaves it to the
    /// default, `system`.
    pub mode: Option<ModeChoice>,
    /// Tokens over the theme's, in every mode: a token document of the design tokens format, which
    /// the runtime reads with the theme.
    pub overrides: Map<String, Value>,
}

/// The desk's theme from `record`, its package's `source` resolved against `base`.
pub(crate) fn theme(
    record: Option<&record::DeskTheme>,
    base: &Base,
    issues: &mut Issues,
) -> DeskTheme {
    let Some(record) = record else {
        return DeskTheme::default();
    };
    let integrity = record.integrity.as_deref();
    let source = match (record.source.as_deref(), integrity) {
        (Some(raw), integrity) => issues.keep(package(raw, integrity, base)),
        (None, Some(_)) => {
            let fix = "give the theme's .tgz as `source`, or remove `integrity`";
            issues.push(Issue::new("theme.integrity", "it pins no theme", fix));
            None
        }
        (None, None) => None,
    };
    DeskTheme {
        source,
        mode: record.mode,
        overrides: record.overrides.clone(),
    }
}

/// Where the theme package listed as `raw`, pinned by `integrity` if given, comes from. Never the
/// URL of a folder, which the runtime cannot list for code, and which could change under the desk.
fn package(raw: &str, integrity: Option<&str>, base: &Base) -> Result<ModuleSource, Issue> {
    let source = entry_source(raw, integrity, |field| format!("theme.{field}"), base)?;
    if let ModuleSource::Remote(url) = &source {
        return Err(Issue::new(
            "theme.source",
            format!("`{url}` is the URL of a folder, whose files could change under the desk"),
            "give the URL of the theme's .tgz with its `integrity`, or install the theme beside the manifest and give its package name",
        ));
    }
    Ok(source)
}
