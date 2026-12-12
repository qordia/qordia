//! The desk's strings: a theme's and its string packages', by locale and key.

use std::collections::BTreeMap;

use crate::catalog::{Entries, Field, field_key, is_name, label_key, string_key};
use crate::locale::Locale;
use qordia_types::catalog_v1::Message;

/// The strings a theme and string packages give, by locale and key, each over those given before.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Strings(BTreeMap<Locale, Entries>);

impl Strings {
    /// Adds `entries`, strings of `locale`, each in place of one given before under its key.
    pub fn add(&mut self, locale: Locale, entries: Entries) {
        self.0.entry(locale).or_default().extend(entries);
    }

    /// Every locale it has strings for.
    pub fn locales(&self) -> impl Iterator<Item = &Locale> {
        self.0.keys()
    }

    /// The module `module`'s own string `name` as plain text, such as the runtime's own
    /// `qordia.desk.quit`, from the first locale of `chain` that has it; a plural's `other` form.
    #[must_use]
    pub fn string(&self, module: &str, name: &str, chain: &[Locale]) -> Option<&str> {
        self.text(&string_key(module, name), chain)
    }

    /// The text of `field` of `id`, a module or something it adds, such as the title of the
    /// setting `qordia.dock.position`, from the first locale of `chain` that has it.
    #[must_use]
    pub fn field(&self, id: &str, field: Field, chain: &[Locale]) -> Option<&str> {
        self.text(&field_key(id, field), chain)
    }

    /// The label of the value `value` of the setting `setting`, such as `left` of
    /// `qordia.dock.position`, from the first locale of `chain` that has it.
    #[must_use]
    pub fn label(&self, setting: &str, value: &str, chain: &[Locale]) -> Option<&str> {
        self.text(&label_key(setting, value), chain)
    }

    /// The text under `key` in the first locale of `chain` that has it.
    fn text(&self, key: &str, chain: &[Locale]) -> Option<&str> {
        let found = chain
            .iter()
            .find_map(|locale| self.0.get(locale)?.get(key))?;
        Some(match found {
            Message::String(text) => text,
            Message::Plural(plural) => &plural.other,
        })
    }

    /// The strings of the module `module` by name, for each locale of `chain` it has any for.
    #[must_use]
    pub fn of_module(&self, module: &str, chain: &[Locale]) -> BTreeMap<String, Entries> {
        let prefix = format!("{module}.");
        let mut found = BTreeMap::new();
        for locale in chain {
            let Some(entries) = self.0.get(locale) else {
                continue;
            };
            let under = entries.range(prefix.clone()..);
            let named: Entries = under
                .map_while(|(key, message)| Some((key.strip_prefix(&prefix)?, message)))
                .filter(|(name, _)| is_name(name))
                .map(|(name, message)| (name.to_owned(), message.clone()))
                .collect();
            if !named.is_empty() {
                found.insert(locale.to_string(), named);
            }
        }
        found
    }
}
