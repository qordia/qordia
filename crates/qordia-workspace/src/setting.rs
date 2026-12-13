//! The values users give modules' settings, and the keys they give commands: where each is kept.
//! The module's manifest says which settings it has, which values they take, and whether a user's
//! value leaves this computer. A user's keys go with them to other computers.

use qordia_core::{AppKey, CoreError, Limit, Timestamp};
use qordia_types::module_manifest_v1::SettingScope;
use serde_json::Value;

use crate::key::Key;
use crate::place::{Kind, Owner, Place, PlatformId, SyncedKind, UserKey};
use crate::save::Documents;
use crate::store::{StoreError, check_value};

// Every setting a module may declare has a key for the user's value.
const _: () = assert!(
    "module/".len() + Limit::AppKeyLength.max() + "/".len() + Limit::SettingNameLength.max()
        <= Limit::DocumentKeyBytes.max()
);

/// A module's setting, or a command's key, for one user: the place and the key of its document,
/// among the user's other settings, which sync with the state service, or among those that stay
/// on this computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingKey {
    place: Place,
    key: Key,
}

impl SettingKey {
    /// The setting `name` of the module whose key is `module`, for `user` of the desk, kept as
    /// `scope` says.
    ///
    /// # Errors
    ///
    /// [`CoreError`] for a name that is no key.
    pub fn new(
        desk: PlatformId,
        user: UserKey,
        module: &AppKey,
        name: &str,
        scope: SettingScope,
    ) -> Result<Self, CoreError> {
        let kind = match scope {
            SettingScope::User => Kind::Synced(SyncedKind::Settings),
            SettingScope::Machine => Kind::LocalSettings,
        };
        let place = users(desk, user, kind);
        let key = Key::of_module_setting(module, name)?;
        Ok(Self { place, key })
    }

    /// The user's key for the command `command`, for `user` of the desk.
    ///
    /// # Errors
    ///
    /// [`CoreError`] for a command whose id is too long, or otherwise no key, as then it takes no
    /// key of the user's.
    pub fn shortcut(desk: PlatformId, user: UserKey, command: &str) -> Result<Self, CoreError> {
        let place = users(desk, user, Kind::Synced(SyncedKind::Settings));
        let key = Key::of_shortcut(command)?;
        Ok(Self { place, key })
    }

    /// The setting whose document is `key` in `place`, if it is a user's setting of a module, or
    /// their key for a command, that syncs.
    #[must_use]
    pub fn at(place: Place, key: Key) -> Option<Self> {
        let is_setting = place.kind == Kind::Synced(SyncedKind::Settings)
            && matches!(place.owner, Owner::User(_))
            && (key.module_setting().is_some() || key.shortcut().is_some());
        is_setting.then_some(Self { place, key })
    }

    /// The user whose it is.
    #[must_use]
    pub const fn owner(&self) -> &Owner {
        &self.place.owner
    }

    /// What it is the user's value of.
    #[must_use]
    pub fn of(&self) -> SettingOf<'_> {
        if let Some(command) = self.key.shortcut() {
            return SettingOf::Command(command);
        }
        debug_assert!(self.key.module_setting().is_some(), "made only for these");
        let (module, name) = self.key.module_setting().unwrap_or_default();
        SettingOf::Module { module, name }
    }
}

/// What a user's value is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingOf<'a> {
    /// The setting `name` of the module whose key is `module`.
    Module {
        /// The module's key.
        module: &'a str,
        /// The setting's name.
        name: &'a str,
    },
    /// The command with this id: the value is the user's key for it.
    Command(&'a str),
}

/// The place of `user`'s documents of `kind` on the desk.
const fn users(desk: PlatformId, user: UserKey, kind: Kind) -> Place {
    Place {
        desk,
        owner: Owner::User(user),
        kind,
    }
}

impl Documents {
    /// The user's value of `at`, if they gave it one.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the store cannot be read.
    pub fn setting(&self, at: &SettingKey) -> Result<Option<Value>, StoreError> {
        let stored = self.store.read(&at.place, &at.key)?;
        Ok(stored.map(|stored| stored.document.value))
    }

    /// Gives `at` the user's `value`, or with `None` none, so that the desk's applies again.
    ///
    /// # Errors
    ///
    /// [`StoreError::Limit`] when the value is too large, and otherwise as [`Self::save`].
    pub fn set_setting(
        &self,
        at: &SettingKey,
        value: Option<Value>,
        now: Timestamp,
    ) -> Result<(), StoreError> {
        let Some(value) = value else {
            return self.remove(&at.place, &at.key);
        };
        check_value(&value)?;
        self.save(&at.place, &at.key, value, now)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use qordia_core::AppId;
    use serde_json::json;

    use super::*;
    use crate::fakes::MemoryStore;

    fn setting(user: &str, name: &str) -> SettingKey {
        kept(user, name, SettingScope::User)
    }

    fn kept(user: &str, name: &str, scope: SettingScope) -> SettingKey {
        let module = AppKey::of(&AppId::parse("acme.toasts").unwrap()).unwrap();
        let desk = PlatformId::parse("trading").unwrap();
        let user = UserKey::of("https://login.example", user);
        SettingKey::new(desk, user, &module, name, scope).unwrap()
    }

    fn documents() -> Documents {
        Documents {
            store: Arc::new(MemoryStore::new()),
            by: "a".into(),
            edited: None,
        }
    }

    #[test]
    fn a_users_value_is_kept_until_they_take_it_back() {
        let documents = documents();
        let (alice, bob) = (setting("alice", "seconds"), setting("bob", "seconds"));
        assert_eq!(documents.setting(&alice), Ok(None));
        documents
            .set_setting(&alice, Some(json!(8)), Timestamp::EPOCH)
            .unwrap();
        assert_eq!(documents.setting(&alice), Ok(Some(json!(8))));
        assert_eq!(documents.setting(&bob), Ok(None), "each user has their own");
        documents
            .set_setting(&alice, None, Timestamp::EPOCH)
            .unwrap();
        assert_eq!(documents.setting(&alice), Ok(None));
        let large = json!("x".repeat(Limit::StateBytes.max()));
        assert!(
            documents
                .set_setting(&alice, Some(large), Timestamp::EPOCH)
                .is_err()
        );
    }

    #[test]
    fn a_users_value_of_a_setting_of_this_computer_never_leaves_it() {
        let documents = documents();
        let roams = setting("alice", "edge");
        let stays = kept("alice", "edge", SettingScope::Machine);
        assert_eq!(stays.place.synced(), None, "it never syncs");
        documents
            .set_setting(&stays, Some(json!("left")), Timestamp::EPOCH)
            .unwrap();
        assert_eq!(documents.setting(&stays), Ok(Some(json!("left"))));
        assert_eq!(
            documents.setting(&roams),
            Ok(None),
            "apart from the one that roams"
        );
    }

    #[test]
    fn a_users_keys_roam_unless_a_commands_id_is_too_long_for_one() {
        let (desk, user) = (
            PlatformId::parse("trading").unwrap(),
            UserKey::of("https://login.example", "alice"),
        );
        let at = SettingKey::shortcut(desk.clone(), user.clone(), "acme.toasts.show").unwrap();
        assert_eq!(at.place.kind, Kind::Synced(SyncedKind::Settings));
        let longest = format!(
            "acme.toasts.{}",
            "a".repeat(Limit::IdLength.max() - "acme.toasts.".len())
        );
        assert!(SettingKey::shortcut(desk, user, &longest).is_err());
    }

    #[test]
    fn only_a_users_module_settings_are_settings() {
        let at = setting("alice", "seconds");
        let seconds = SettingOf::Module {
            module: "acme-toasts",
            name: "seconds",
        };
        assert_eq!(at.of(), seconds);
        assert_eq!(
            SettingKey::at(at.place.clone(), at.key.clone()),
            Some(at.clone())
        );
        let default = Key::parse("defaultWorkspace").unwrap();
        assert_eq!(SettingKey::at(at.place.clone(), default), None);
        let key = Key::of_shortcut("acme.toasts.show").unwrap();
        let shortcut = SettingKey::at(at.place.clone(), key).unwrap();
        assert_eq!(shortcut.of(), SettingOf::Command("acme.toasts.show"));
        let team = Place {
            owner: Owner::TeamOf(UserKey::anyone()),
            ..at.place.clone()
        };
        assert_eq!(SettingKey::at(team, at.key), None);
    }
}
