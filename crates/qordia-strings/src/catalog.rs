//! A catalog: the strings of one locale, by key, as a string package or a theme gives them.

use std::collections::BTreeMap;

use qordia_core::Limit;
use qordia_manifest::{Issue, Issues, decode, is_module_id, key_path, within};
use qordia_types::catalog_v1::{Catalog, Message};

const SCHEMA: &str = "schemas/catalog.v1.json";

/// Strings by key, such as `qordia.dock.pin`.
pub type Entries = BTreeMap<String, Message>;

/// Whether `key` names a module's string, such as `qordia.dock.pin`: a module's id, a `.`, and a
/// name of letters and digits that starts with a letter.
fn is_key(key: &str) -> bool {
    key.rsplit_once('.').is_some_and(|(module, name)| {
        is_module_id(module)
            && name.bytes().next().is_some_and(|b| b.is_ascii_alphabetic())
            && name.bytes().all(|b| b.is_ascii_alphanumeric())
            && Limit::StringNameLength.check(name.len()).is_ok()
    })
}

/// The strings in `bytes`, the catalog file `file` such as `strings/fr.json`, by key, with each
/// problem in `issues`, at its path in the file.
pub fn catalog(bytes: &[u8], file: &str, issues: &mut Issues) -> Entries {
    let decoded = decode::<Catalog>(bytes, SCHEMA).map_err(|issue| Issue {
        path: format!("{file} {}", issue.path),
        ..issue
    });
    let Some(Catalog(entries)) = issues.keep(decoded) else {
        return Entries::new();
    };
    let fix = format!("keep to {} strings a locale", Limit::StringEntries.max());
    if !within(file, entries.len(), Limit::StringEntries, &fix, issues) {
        return Entries::new();
    }
    let mut kept = Entries::new();
    for (key, message) in entries {
        if key == "$schema" {
            continue;
        }
        if is_key(&key) {
            kept.insert(key, message);
        } else {
            issues.push(Issue::new(
                key_path(file, &key),
                format!("`{key}` is not the key of a module's string"),
                "use the module's id, a `.` and a name of letters and digits, such as `qordia.dock.pin`",
            ));
        }
    }
    kept
}
