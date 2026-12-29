//! The settings of the desk, its own and its modules': the value each has for the user, the
//! user's own values, and telling pages when one changes.

use qordia_core::{AppId, AppKey, CoreError, lock};
use qordia_modules::{
    CHANNEL_BORDER, CHANNEL_ICON, CHANNEL_NAME, DESK_ID, Declared, LOCALE, Loaded, Registry,
    SNAP_DISTANCE, SNAP_WINDOWS, Source, TAB_CHANNELS, TAB_CLOSE_BUTTONS, TAB_ICONS, TABS,
    THEME_MODE,
};
use qordia_permissions::{Command, check_command};
use qordia_types::desk_setting_changed_v1::{DeskSettingChanged, DeskSettingChangedType};
use qordia_types::setting_changed_v1::{SettingChanged, SettingChangedType};
use qordia_workspace::{Owner, SettingKey, SettingOf, UserKey};
use serde::Deserialize;
use serde_json::Value;

use super::Runtime;
use super::answers::Answer;
use super::calls::read;
use crate::error::RuntimeError;
use crate::events::Event;

/// A call naming a setting, with the user's new value of it.
#[derive(Deserialize)]
pub(super) struct SettingCall {
    pub(super) setting: String,
    /// None takes the user's value back.
    pub(super) value: Option<Value>,
}

impl Runtime {
    /// `get_setting` and `set_setting`, from a page of `loaded`, with `args`, as
    /// [`Self::set_user_setting`] sets one.
    pub(super) fn run_settings(
        &self,
        loaded: &Loaded,
        call: Command,
        args: &Value,
    ) -> Result<Answer, RuntimeError> {
        let SettingCall { setting, value } = read(args)?;
        let id = &loaded.module.id;
        let Some(declared) = self.all_modules.declared(id, &setting) else {
            let module = id.clone();
            return Err(RuntimeError::NoSetting { module, setting });
        };
        match call {
            Command::GetSetting => {
                let user = self
                    .documents
                    .setting(&self.key_of(&declared, self.user()?)?)?;
                let (value, _) = self.value_of(&declared, user.as_ref());
                Ok(Answer::Value(Some(value)))
            }
            Command::SetSetting => {
                self.set_user_setting(&declared, value)?;
                Ok(Answer::Passed)
            }
            other => Err(RuntimeError::NotAnApp(other)),
        }
    }

    /// Gives `declared` the signed-in user's `value`, or with `None` takes theirs back, so that
    /// the team's or the desk's applies again. Setting the value the user has changes nothing, so
    /// nothing syncs and no page hears of it. Policy may lock a setting, and then the user may not
    /// set it at all.
    pub(super) fn set_user_setting(
        &self,
        declared: &Declared<'_>,
        value: Option<Value>,
    ) -> Result<(), RuntimeError> {
        let id = declared.id();
        if self.all_modules.is_locked(&id) {
            return Err(RuntimeError::Locked(id));
        }
        if let Some(value) = &value {
            declared.check(value).map_err(RuntimeError::BadCall)?;
        }
        let at = self.key_of(declared, self.user()?)?;
        if self.keep_users(&at, value)? {
            self.setting_changed(&at);
        }
        Ok(())
    }

    /// Keeps `value` at `at` as the user's, or with `None` takes theirs back. Whether that changes
    /// it: keeping the value it has changes nothing, so nothing syncs.
    pub(super) fn keep_users(
        &self,
        at: &SettingKey,
        value: Option<Value>,
    ) -> Result<bool, RuntimeError> {
        if self.documents.setting(at)? == value {
            return Ok(false);
        }
        self.documents
            .set_setting(at, value, self.ports.clock.now())?;
        Ok(true)
    }

    /// The value of `declared` for a user whose own is `user`, and where it comes from.
    pub(super) fn value_of(
        &self,
        declared: &Declared<'_>,
        user: Option<&Value>,
    ) -> (Value, Source) {
        let own_desk = declared
            .module
            .is_none()
            .then(|| self.own_desk(declared.name));
        // The team's value may be one for the user's roles.
        let admitted = self.admitted_now();
        let modules = admitted.as_ref().map(|it| &it.modules);
        modules
            .unwrap_or(&self.all_modules)
            .valued(declared, user, own_desk.flatten().as_ref())
    }

    /// The value of the runtime's own setting `name` as it is now: the signed-in user's, unless
    /// policy locks it, else the team's, the desk's or its default.
    pub(super) fn own_value(&self, name: &str) -> Option<Value> {
        self.own_value_for(name, self.user().ok())
    }

    /// The value of the runtime's own setting `name` for `user`, as [`Self::own_value`].
    pub(super) fn own_value_for(&self, name: &str, user: Option<UserKey>) -> Option<Value> {
        let declared = self.all_modules.own(name)?;
        let at = user.and_then(|user| self.key_of(&declared, user).ok());
        let kept = at.and_then(|at| self.documents.setting(&at).ok()).flatten();
        Some(self.value_of(&declared, kept.as_ref()).0)
    }

    /// Whether the runtime's own setting `name` is on for the one whose windows are open, also while the desk
    /// is locked.
    pub(super) fn is_on(&self, name: &str) -> bool {
        let value = self.own_value_for(name, self.owner());
        value.and_then(|value| value.as_bool()).unwrap_or_default()
    }

    /// Tells pages what the value of the setting at `at` has become, when it is the signed-in
    /// user's, kept where the setting is now, and policy does not lock it, as then the user's
    /// value is not used: the pages with `settings.manage`, and the pages of its module, or for
    /// the desk's mode, every page.
    pub(super) fn setting_changed(&self, at: &SettingKey) {
        let Ok(user) = self.user() else { return };
        if *at.owner() != Owner::User(user.clone()) {
            return;
        }
        let SettingOf::Module { module, name } = at.of() else {
            return;
        };
        let modules = &self.admitted().modules;
        let Some(declared) = declared_at(modules, module, name) else {
            return;
        };
        // A copy kept elsewhere, from when the setting had another scope, is not the user's value.
        if self.key_of(&declared, user.clone()).ok().as_ref() != Some(at)
            || self.all_modules.is_locked(&declared.id())
        {
            return;
        }
        self.tell_managers(&declared, &user);
        match declared.module {
            Some(loaded) => self.tell_module(loaded, &declared, at),
            None if declared.name == THEME_MODE => self.theme_changed(),
            None if declared.name == LOCALE => self.locale_changed(),
            None => self.redress_soon(),
        }
    }

    /// Tells the pages with `settings.manage` the value of `declared` for `user` now.
    fn tell_managers(&self, declared: &Declared<'_>, user: &UserKey) {
        let audience = self.audience(|who| check_command(who, Command::ListSettings).is_ok());
        if audience.is_empty() {
            return;
        }
        // Each event reads the value in its turn, so the last one has the value that stays.
        let _turn = lock(&self.telling);
        let setting = match self.setting_info(declared, user, &self.texts()) {
            Ok(setting) => setting,
            Err(error) => return tracing::warn!(%error, "cannot read a setting that changed"),
        };
        let event = Event::DeskSettingChanged(Box::new(DeskSettingChanged {
            type_: DeskSettingChangedType::DeskSettingChanged,
            setting,
        }));
        self.announce(&event, &audience);
    }

    /// Tells the pages of `loaded` the value of its setting `declared`, whose user's value is at
    /// `at`.
    fn tell_module(&self, loaded: &Loaded, declared: &Declared<'_>, at: &SettingKey) {
        let audience = self.module_instances(|l| l.module.id == loaded.module.id);
        let _turn = lock(&self.telling);
        let user = match self.documents.setting(at) {
            Ok(user) => user,
            Err(error) => return tracing::warn!(%error, "cannot read a setting that changed"),
        };
        let (value, _) = self.value_of(declared, user.as_ref());
        let event = SettingChanged {
            type_: SettingChangedType::SettingChanged,
            setting: declared.name.to_owned(),
            value,
        };
        self.announce(&Event::SettingChanged(event), &audience);
    }

    /// Where `user`'s value of `declared` is kept.
    pub(super) fn key_of(
        &self,
        declared: &Declared<'_>,
        user: UserKey,
    ) -> Result<SettingKey, RuntimeError> {
        let desk = self.manifest.platform().id.clone();
        let module = match declared.module {
            Some(loaded) => loaded.module.id.key().clone(),
            None => own_key()?,
        };
        let scope = declared.setting.scope.unwrap_or_default();
        Ok(SettingKey::new(desk, user, &module, declared.name, scope)?)
    }

    /// The desk's value of its own setting `name`, if its manifest gives one where it keeps it.
    fn own_desk(&self, name: &str) -> Option<Value> {
        let (theme, windows) = (self.manifest.theme(), self.manifest.windows());
        match name {
            THEME_MODE => theme.mode.map(|mode| Value::from(mode.to_string())),
            CHANNEL_ICON => theme.channels.icon.map(Value::from),
            CHANNEL_NAME => theme.channels.name.map(Value::from),
            CHANNEL_BORDER => theme.channels.border.map(Value::from),
            SNAP_WINDOWS => windows.snap.map(Value::from),
            SNAP_DISTANCE => windows.snap_distance.map(Value::from),
            TABS => windows.tabs.map(Value::from),
            TAB_ICONS => windows.tab_icons.map(Value::from),
            TAB_CLOSE_BUTTONS => windows.tab_close_buttons.map(Value::from),
            TAB_CHANNELS => windows.tab_channels.map(Value::from),
            _ => None,
        }
    }
}

/// The setting `name` of the one of `modules` whose key is `module`, or of the desk's own.
fn declared_at<'a>(modules: &'a Registry, module: &str, name: &str) -> Option<Declared<'a>> {
    if own_key().is_ok_and(|key| key.as_str() == module) {
        return modules.own(name);
    }
    let mut all = modules.modules().iter();
    let loaded = all.find(|l| l.module.id.key().as_str() == module)?;
    modules.declared(&loaded.module.id, name)
}

/// The key the runtime's own settings are kept under.
fn own_key() -> Result<AppKey, CoreError> {
    AppKey::of(&AppId::parse(DESK_ID)?)
}
