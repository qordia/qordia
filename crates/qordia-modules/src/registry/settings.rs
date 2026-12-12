//! The settings of the desk, the runtime's own and its modules', and the value each has for a
//! user, with where it comes from.

use qordia_types::module_manifest_v1::Setting;
use serde_json::Value;

use super::{Loaded, Registry};
use crate::desk;
use crate::id::{DESK_ID, ModuleId};
use crate::locks::setting_id;
use crate::settings::check_value;

/// Where a setting's value, or a command's key, comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The setting's default, or the command's own key.
    Declared,
    /// The desk's manifest.
    Desk,
    /// The team's defaults.
    Team,
    /// The user.
    User,
}

/// A setting of the desk: one of the runtime's own, or a module's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Declared<'a> {
    /// The module that declares it, or `None` for the runtime's own.
    pub module: Option<&'a Loaded>,
    /// Its name.
    pub name: &'a str,
    /// Its declaration.
    pub setting: &'a Setting,
}

impl Declared<'_> {
    /// The id of its module, or [`DESK_ID`] for the runtime's own.
    #[must_use]
    pub fn module_id(&self) -> &str {
        self.module
            .map_or(DESK_ID, |loaded| loaded.module.id.as_str())
    }

    /// Its id, as policy and the team's defaults name it, such as `qordia.dock.position`.
    #[must_use]
    pub fn id(&self) -> String {
        setting_id(self.module_id(), self.name)
    }

    /// Checks a value a user gives it.
    ///
    /// # Errors
    ///
    /// Why it does not allow `value`, for people.
    pub fn check(&self, value: &Value) -> Result<(), String> {
        check_value(self.setting, value)
    }
}

impl Registry {
    /// Every setting of the desk: the runtime's own, then each module's, in the desk's order, by
    /// name.
    #[must_use]
    pub fn declarations(&self) -> Vec<Declared<'_>> {
        let own = self.own.0.iter().map(|(name, setting)| Declared {
            module: None,
            name,
            setting,
        });
        let theirs = self.modules.iter().flat_map(|loaded| {
            let settings = loaded.module.contributes.settings.iter();
            settings.map(move |(name, setting)| Declared {
                module: Some(loaded),
                name,
                setting,
            })
        });
        own.chain(theirs).collect()
    }

    /// The setting `id`: its module's id, a `.` and its name, or for one of the runtime's own,
    /// [`DESK_ID`] and its name.
    #[must_use]
    pub fn declaration(&self, id: &str) -> Option<Declared<'_>> {
        let name = |module: &str| id.strip_prefix(module)?.strip_prefix('.');
        if let Some(name) = name(DESK_ID) {
            return self.own(name);
        }
        self.modules.iter().find_map(|loaded| {
            let settings = &loaded.module.contributes.settings;
            let (name, setting) = settings.get_key_value(name(loaded.module.id.as_str())?)?;
            let module = Some(loaded);
            Some(Declared {
                module,
                name,
                setting,
            })
        })
    }

    /// The value of `declared` for a user whose own is `user`, and where it comes from: the
    /// user's when the setting allows it and policy does not lock the setting, else the team's,
    /// else the desk's when the setting allows it, else the default. A module's desk value is in
    /// its entry; `own_desk` is the desk's value of one of the runtime's own, which its manifest
    /// keeps elsewhere, such as `theme.mode`.
    #[must_use]
    pub fn valued(
        &self,
        declared: &Declared<'_>,
        user: Option<&Value>,
        own_desk: Option<&Value>,
    ) -> (Value, Source) {
        let Declared {
            module,
            name,
            setting,
        } = *declared;
        let desk = module.map_or(own_desk, |loaded| loaded.entry.settings.get(name));
        let id = declared.id();
        let allowed = |value: &&Value| check_value(setting, value).is_ok();
        let layers = [
            (user.filter(|_| !self.is_locked(&id)), Source::User),
            (self.team.get(&id), Source::Team),
            (desk, Source::Desk),
        ];
        let mut layers = layers.into_iter();
        let found = layers.find_map(|(value, from)| Some((value.filter(allowed)?, from)));
        let (value, from) = found.unwrap_or((&setting.default, Source::Declared));
        (value.clone(), from)
    }

    /// The runtime's own setting `name`, such as [`THEME_MODE`](crate::THEME_MODE).
    #[must_use]
    pub fn own(&self, name: &str) -> Option<Declared<'_>> {
        let (name, setting) = self.own.0.get_key_value(name)?;
        let module = None;
        Some(Declared {
            module,
            name,
            setting,
        })
    }

    /// Offers `locales`, each a locale the desk has strings for, as values of the runtime's own
    /// setting [`LOCALE`](crate::LOCALE). Before [`set_team`](Self::set_team), so the team may
    /// pick one of them.
    pub fn set_locales<'a>(&mut self, locales: impl IntoIterator<Item = &'a str>) {
        self.own = desk::declare(locales);
    }

    /// The setting `name` of the module `module`, when it declares one.
    #[must_use]
    pub fn declared(&self, module: &ModuleId, name: &str) -> Option<Declared<'_>> {
        let loaded = self.module(module)?;
        let (name, setting) = loaded.module.contributes.settings.get_key_value(name)?;
        let module = Some(loaded);
        Some(Declared {
            module,
            name,
            setting,
        })
    }
}
