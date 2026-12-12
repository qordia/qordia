//! The desk's strings: a theme's and its string packages', by locale and key.

use std::collections::BTreeMap;

use crate::catalog::Entries;
use crate::locale::Locale;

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
                .filter(|(name, _)| !name.contains('.'))
                .map(|(name, message)| (name.to_owned(), message.clone()))
                .collect();
            if !named.is_empty() {
                found.insert(locale.to_string(), named);
            }
        }
        found
    }
}
