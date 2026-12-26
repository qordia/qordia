//! The desk's strings in the locale the user picks: what each module's page gets, and its page
//! loaded again when the locale changes.

use qordia_core::lock;
use qordia_modules::{LOCALE, SYSTEM_LOCALE};
use qordia_permissions::Principal;
use qordia_strings::{Locale, Strings};
use qordia_types::StringsInfo;
use serde_json::Value;

use super::Runtime;
use super::answers::Answer;
use super::modules::of;

impl Runtime {
    /// The runtime with the strings of the desk's theme and string packages, `strings`, on a
    /// computer whose locale is `system`, if known.
    #[must_use]
    pub fn with_strings(mut self, strings: Strings, system: Option<Locale>) -> Self {
        self.strings = strings;
        self.system_locale = system;
        self
    }

    /// The locales the desk's strings come from, first to last: the one the setting
    /// `qordia.desk.locale` has, else the system's, then each more general one, then English. The
    /// user's value holds while the desk is locked, as the desk is still theirs.
    pub(super) fn locale_chain(&self) -> Vec<Locale> {
        let picked = self.own_value_for(LOCALE, self.owner());
        let picked = picked.as_ref().and_then(Value::as_str);
        let picked = picked.filter(|picked| *picked != SYSTEM_LOCALE);
        let locale = picked.and_then(|picked| Locale::parse(picked).ok());
        let locale = locale.or_else(|| self.system_locale.clone());
        locale.unwrap_or_else(Locale::fallback).chain()
    }

    /// `get_strings`: the locales of the chain, and what the page of `who` gets of the desk's
    /// strings for them: its module's, if it is a module's page.
    pub(super) fn strings_for(&self, who: Principal<'_>) -> Answer {
        let chain = self.locale_chain();
        // Pages given strings since the chain changed and before the desk heard of it are loaded
        // again with the rest.
        lock(&self.given_locales).get_or_insert_with(|| chain.clone());
        let id = of(who).map(|loaded| loaded.module.id.as_str());
        Answer::Strings(Box::new(strings_info(&self.strings, &chain, id)))
    }

    /// Shows the desk's own text and app windows' titles in the locale picked now, and loads the
    /// page of each module again, where it is, when the locales of the desk's strings are no longer
    /// those module pages were given: a page takes its strings as it starts. The resolver's window
    /// is hidden first, as the choices it was asked are cancelled as it goes.
    pub(super) fn locale_changed(&self) {
        self.retext();
        self.redress_soon();
        let chain = self.locale_chain();
        {
            let mut given = lock(&self.given_locales);
            if given.as_ref().is_none_or(|given| *given == chain) {
                return;
            }
            *given = Some(chain);
        }
        let asking = self.asking_page();
        for instance in self.module_instances(|_| true) {
            let hidden = if asking.as_ref() == Some(&instance) {
                self.show_window(&instance, false, false)
            } else {
                Ok(())
            };
            match hidden.and_then(|()| Ok(self.ports.host.reload(&instance)?)) {
                Ok(()) => tracing::info!(%instance, "reloading a module's window, in a new locale"),
                Err(error) => tracing::warn!(%instance, %error, "cannot reload a module's window"),
            }
        }
    }
}

/// The locales of `chain`, and the strings of `strings` for them that the module `module` shows,
/// by name: none for no module.
pub(super) fn strings_info(
    strings: &Strings,
    chain: &[Locale],
    module: Option<&str>,
) -> StringsInfo {
    StringsInfo {
        strings: module
            .map(|id| strings.of_module(id, chain))
            .unwrap_or_default(),
        chain: chain.iter().map(ToString::to_string).collect(),
    }
}
