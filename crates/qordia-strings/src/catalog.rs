//! A catalog: the strings of one locale, by key, as a string package or a theme gives them.

use std::collections::BTreeMap;

use qordia_core::Limit;
use qordia_manifest::{Issue, Issues, decode, is_identifier, is_module_id, key_path, within};
use qordia_types::catalog_v1::{Catalog, Message};

const SCHEMA: &str = "schemas/catalog.v1.json";

/// Strings by key, such as `qordia.dock.apps`.
pub type Entries = BTreeMap<String, Message>;

/// What a manifest says of a module or something it adds that a catalog may give the text of,
/// under the id, a `#` and its name, such as `acme.audit.show#title`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    /// Its title.
    Title,
    /// Its description.
    Description,
}

impl Field {
    const ALL: [Self; 2] = [Self::Title, Self::Description];

    const fn name(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Description => "description",
        }
    }
}

/// The key of `module`'s own string `name`, such as `qordia.dock.apps`.
pub(crate) fn string_key(module: &str, name: &str) -> String {
    format!("{module}.{name}")
}

/// The key of `field` of `id`, such as `acme.audit.show#title`.
pub(crate) fn field_key(id: &str, field: Field) -> String {
    format!("{id}#{}", field.name())
}

/// The key of the label of the setting `setting`'s value `value`, such as
/// `qordia.dock.position=left`.
pub(crate) fn label_key(setting: &str, value: &str) -> String {
    format!("{setting}={value}")
}

/// Whether `key` names a string a catalog may give: one of a module's own, such as
/// `qordia.dock.apps`; the text a manifest gives a module or something it adds, such as
/// `qordia.dock#title` or `qordia.dock.position#description`; or the label of a setting's value,
/// such as `qordia.dock.position=left`. An id holds neither `=` nor `#`, and a value may.
fn is_key(key: &str) -> bool {
    if let Some((setting, value)) = key.split_once('=') {
        return is_id(setting)
            && !value.is_empty()
            && Limit::StringNameLength.check(value.len()).is_ok();
    }
    if let Some((id, field)) = key.split_once('#') {
        return is_id(id) && Field::ALL.iter().any(|each| each.name() == field);
    }
    key.rsplit_once('.')
        .is_some_and(|(module, name)| is_module_id(module) && is_name(name))
}

/// Whether `name` may name a module's own string: letters and digits, starting with a letter.
pub(crate) fn is_name(name: &str) -> bool {
    name.bytes().next().is_some_and(|b| b.is_ascii_alphabetic())
        && name.bytes().all(|b| b.is_ascii_alphanumeric())
        && Limit::StringNameLength.check(name.len()).is_ok()
}

/// Whether `id` may be the id of a module, or of a setting, command or other thing it adds.
fn is_id(id: &str) -> bool {
    is_identifier(id, Limit::IdLength)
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
                "use the module's id, a `.` and a name of letters and digits, such as \
                 `qordia.dock.apps`; an id and `#title` or `#description`, such as \
                 `qordia.dock.position#title`; or a setting's id, `=` and a value, such as \
                 `qordia.dock.position=left`",
            ));
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_the_runtime_looks_up_are_keys_a_catalog_may_give() {
        let keys = [
            string_key("qordia.desk", "quit"),
            field_key("acme.audit", Field::Title),
            field_key("acme.audit.page_size", Field::Description),
            label_key("acme.colors.accent", "#ff0000"),
        ];
        for key in keys {
            assert!(is_key(&key), "{key}");
        }
    }
}
