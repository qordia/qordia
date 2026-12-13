//! Every setting of the desk and key of its commands, for a settings page with `settings.manage`:
//! listing them for the user, and giving the user's own values and keys.

use qordia_manifest::Hotkey;
use qordia_modules::{DESK_ID, Declared, Shortcut, Source, key_holder};
use qordia_permissions::Command;
use qordia_types::desk_setting_changed_v1::{SettingFrom, SettingInfo, SettingModule};
use qordia_types::shortcut_info_v1::{ShortcutInfo, ShortcutInfoFrom};
use qordia_workspace::{SettingKey, UserKey};
use serde::Deserialize;
use serde_json::Value;

use super::Runtime;
use super::answers::Answer;
use super::calls::read;
use super::settings::SettingCall;
use super::texts::Texts;
use crate::error::RuntimeError;

impl Runtime {
    /// `list_settings`, `set_any_setting`, `list_shortcuts` and `set_shortcut`, with `args`.
    pub(super) fn run_desk_settings(
        &self,
        call: Command,
        args: &Value,
    ) -> Result<Answer, RuntimeError> {
        #[derive(Deserialize)]
        struct KeyCall {
            command: String,
            /// The user's new key; none takes theirs back.
            key: Option<String>,
        }
        match call {
            Command::ListSettings => Ok(Answer::Settings(self.list_settings()?)),
            Command::SetAnySetting => {
                let SettingCall { setting, value } = read(args)?;
                let admitted = self.admitted();
                let declared = admitted.modules.declaration(&setting);
                let declared = declared.ok_or(RuntimeError::UnknownSetting(setting))?;
                self.set_user_setting(&declared, value)?;
                Ok(Answer::Passed)
            }
            Command::ListShortcuts => {
                let keys = self.users_keys(&self.user()?);
                let shortcuts = self.admitted().modules.shortcuts(&keys);
                let (shortcuts, texts) = (shortcuts.iter(), self.texts());
                let info = shortcuts.map(|shortcut| self.shortcut_info(shortcut, &texts));
                Ok(Answer::Shortcuts(info.collect()))
            }
            Command::SetShortcut => {
                let KeyCall { command, key } = read(args)?;
                self.set_shortcut(&command, key.as_deref())?;
                Ok(Answer::Passed)
            }
            other => Err(RuntimeError::NotAnApp(other)),
        }
    }

    /// Every setting of the desk, with its value for the signed-in user.
    fn list_settings(&self) -> Result<Vec<SettingInfo>, RuntimeError> {
        let user = self.user()?;
        let admitted = self.admitted();
        let (declared, texts) = (admitted.modules.declarations(), self.texts());
        let each = declared
            .iter()
            .map(|declared| self.setting_info(declared, &user, &texts));
        each.collect()
    }

    /// `declared`, with its value for `user`, its text in `texts`.
    pub(super) fn setting_info(
        &self,
        declared: &Declared<'_>,
        user: &UserKey,
        texts: &Texts<'_>,
    ) -> Result<SettingInfo, RuntimeError> {
        let kept = self
            .documents
            .setting(&self.key_of(declared, user.clone())?)?;
        let (value, from) = self.value_of(declared, kept.as_ref());
        let id = declared.id();
        let title = declared.module.map_or_else(
            || texts.title(DESK_ID, "Desk"),
            |loaded| texts.module_title(loaded),
        );
        Ok(SettingInfo {
            declaration: texts.setting(&id, declared.setting),
            labels: texts.labels(&id, declared.setting),
            from: setting_from(from),
            locked: self.all_modules.is_locked(&id),
            module: SettingModule {
                id: declared.module_id().to_owned(),
                title,
            },
            name: declared.name.to_owned(),
            id,
            value,
        })
    }

    /// `shortcut` as pages get it, titled in `texts`.
    fn shortcut_info(&self, shortcut: &Shortcut, texts: &Texts<'_>) -> ShortcutInfo {
        ShortcutInfo {
            command: self.command_info(&shortcut.command, texts),
            from: shortcut_from(shortcut.from),
            locked: shortcut.locked,
        }
    }

    /// Gives `command` the signed-in user's key `raw`, or with `None` takes theirs back. Policy
    /// may lock the command's key, and the key it would have, the user's or once theirs is taken
    /// back the team's, the desk's or its own, is refused when another command has it, naming
    /// that command.
    fn set_shortcut(&self, command: &str, raw: Option<&str>) -> Result<(), RuntimeError> {
        let admitted = self.admitted();
        let Some(contributed) = admitted.modules.command(command) else {
            return Err(RuntimeError::NoCommand(command.to_owned()));
        };
        if admitted.modules.is_locked(command) {
            return Err(RuntimeError::Locked(command.to_owned()));
        }
        let user = self.user()?;
        let desk = self.manifest.platform().id.clone();
        let at = SettingKey::shortcut(desk, user.clone(), command).map_err(|_| {
            RuntimeError::BadCall(format!(
                "the id of `{command}` is too long for a user's key"
            ))
        })?;
        let parse = |raw: &str| {
            let key = Hotkey::parse(raw, "key");
            key.map_err(|issue| {
                RuntimeError::BadCall(format!("`{raw}` is no key: {}", issue.problem))
            })
        };
        let key = raw.map(parse).transpose()?;
        if let Some(wanted) = key.as_ref().or(contributed.item.hotkey.as_ref()) {
            let now = admitted.modules.keyed(&self.users_keys(&user));
            if let Some(holder) = key_holder(&now, wanted, command) {
                let (key, holder) = (wanted.to_string(), holder.item.id.clone());
                return Err(RuntimeError::KeyTaken { key, holder });
            }
        }
        if self.keep_users(&at, key.map(|key| Value::from(key.to_string())))? {
            self.refresh_keys();
        }
        Ok(())
    }
}

/// `from` as pages get it for a setting.
const fn setting_from(from: Source) -> SettingFrom {
    match from {
        Source::Declared => SettingFrom::Default,
        Source::Desk => SettingFrom::Desk,
        Source::Team => SettingFrom::Team,
        Source::User => SettingFrom::User,
    }
}

/// `from` as pages get it for a command's key.
const fn shortcut_from(from: Source) -> ShortcutInfoFrom {
    match from {
        Source::Declared => ShortcutInfoFrom::Module,
        Source::Desk => ShortcutInfoFrom::Desk,
        Source::Team => ShortcutInfoFrom::Team,
        Source::User => ShortcutInfoFrom::User,
    }
}
