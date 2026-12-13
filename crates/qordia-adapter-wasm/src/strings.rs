//! The test desk's strings, as its string packages would give them, read from JSON.

use std::collections::BTreeMap;

use qordia_modules::Registry;
use qordia_strings::{Locale, Strings, catalogs_in};
use qordia_theme::{MemoryTheme, ThemeFile};
use serde_json::Value;

/// The strings of `catalogs`, a JSON object of catalogs by locale, such as
/// `{ "fr": { "qordia.dock.apps": "Applications" } }`, read as the runtime reads a package's strings
/// folder, whose locales `modules` then offers for the setting `qordia.desk.locale`. Unlike the
/// runtime, which leaves out a package with a problem, a test desk fails.
pub(crate) fn desk_strings(catalogs: &str, modules: &mut Registry) -> Result<Strings, String> {
    let bad = |problem: String| format!("`strings`: {problem}");
    let catalogs: BTreeMap<String, Value> =
        serde_json::from_str(catalogs).map_err(|e| bad(e.to_string()))?;
    let mut files = MemoryTheme::default();
    for (locale, catalog) in catalogs {
        files.insert(format!("strings/{locale}.json"), catalog.to_string());
    }
    let folder = ThemeFile::parse("strings").map_err(bad)?;
    let found = catalogs_in(&files, &folder).map_err(|e| bad(e.to_string()))?;
    let mut strings = Strings::default();
    for (locale, entries) in found {
        strings.add(locale, entries);
    }
    modules.set_locales(strings.locales().map(Locale::as_str));
    Ok(strings)
}

/// The system's locale, `raw`, if the test gives one.
pub(crate) fn system_locale(raw: Option<String>) -> Result<Option<Locale>, String> {
    let parsed = raw.map(|raw| Locale::parse(&raw)).transpose();
    parsed.map_err(|problem| format!("`locale`: {problem}"))
}
