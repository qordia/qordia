//! The desk's hotkeys. The operating system gives them to the desk only while one of its windows
//! has the keyboard, so they never take keys from other programs. When in doubt they are off: a
//! window that hides or closes loses the keyboard whatever the host reports, and nobody gets it
//! back without the host saying so.

use std::collections::BTreeMap;

use qordia_core::{InstanceId, lock};
use qordia_manifest::Hotkey;
use qordia_modules::{Command, Contributed};
use qordia_workspace::{SettingKey, UserKey};
use serde_json::Value;

use super::Runtime;

impl Runtime {
    /// The user pressed `hotkey` in one of the desk's windows: runs its command for them. The
    /// system may still give the desk a key for a moment after the keyboard has left it.
    pub fn press(&self, hotkey: &Hotkey) {
        if lock(&self.keyboard).is_none() {
            return tracing::debug!(%hotkey, "a hotkey pressed outside the desk");
        }
        let keys = lock(&self.keys);
        // The system names a key as it was asked for it, which may be another way of writing it
        // since the keys changed, such as CmdOrCtrl+K for Ctrl+K.
        let runs =
            |c: &&Contributed<Command>| c.item.hotkey.as_ref().is_some_and(|k| k.overlaps(hotkey));
        let Some(command) = keys.iter().find(runs) else {
            return tracing::warn!(%hotkey, "no command has this hotkey");
        };
        let command = command.item.id.clone();
        drop(keys);
        self.run_for_user(&command);
    }

    /// Gives commands the signed-in user's keys, read again, before the others, and the system
    /// the desk's hotkeys again if they change while the desk has the keyboard. With nobody signed
    /// in the keyboard is about to go, so the system is not told.
    pub(super) fn refresh_keys(&self) {
        let holder = lock(&self.keyboard);
        let user = self.user();
        let given = user.as_ref().map(|user| self.users_keys(user));
        let keyed = self.admitted().modules.keyed(&given.unwrap_or_default());
        let mut keys = lock(&self.keys);
        if *keys == keyed {
            return;
        }
        *keys = keyed;
        let wanted = (holder.is_some() && user.is_ok()).then(|| hotkeys(&keys));
        drop(keys);
        if let Some(wanted) = wanted {
            self.ports.hotkeys.set(&wanted);
        }
    }

    /// The keys `user` gave commands, by command id. A key that cannot be read is passed over.
    pub(super) fn users_keys(&self, user: &UserKey) -> BTreeMap<String, Hotkey> {
        let desk = self.manifest.platform().id.clone();
        let modules = &self.admitted().modules;
        let commands = modules.commands().iter().map(|c| c.item.id.as_str());
        let given = commands.filter_map(|command| {
            let at = SettingKey::shortcut(desk.clone(), user.clone(), command).ok()?;
            let kept = self.documents.setting(&at);
            let kept = kept.inspect_err(|error| tracing::warn!(%error, "cannot read a key"));
            let Some(Value::String(raw)) = kept.ok().flatten() else {
                return None;
            };
            let key = Hotkey::parse(&raw, "shortcut");
            let key = key.inspect_err(|error| tracing::warn!(%error, command, "a key is no key"));
            Some((command.to_owned(), key.ok()?))
        });
        given.collect()
    }

    /// The host reports that the window of `instance` gained or lost the keyboard.
    pub(super) fn keyboard_moved(&self, instance: &InstanceId, focused: bool) {
        self.with_keyboard(|holder| {
            if focused {
                *holder = Some(instance.clone());
            } else if holder.as_ref() == Some(instance) {
                *holder = None;
            }
        });
        if focused {
            self.seen(instance);
        }
    }

    /// Whether the window of `instance` has the keyboard.
    pub(super) fn has_keyboard(&self, instance: &InstanceId) -> bool {
        lock(&self.keyboard).as_ref() == Some(instance)
    }

    /// Takes the keyboard from a window that has hidden, or from all of them while nobody is
    /// signed in.
    pub(super) fn recheck_keyboard(&self) {
        self.with_keyboard(|_| {});
    }

    /// Makes `change` to the window that has the keyboard, which must be an app's window or a
    /// module's that its module shows, while someone is signed in. Then asks the system for the
    /// desk's hotkeys, or for none, if that changes whether the desk should have them.
    fn with_keyboard(&self, change: impl FnOnce(&mut Option<InstanceId>)) {
        let mut holder = lock(&self.keyboard);
        let was = holder.is_some();
        change(&mut holder);
        let shown = |instance: &InstanceId| {
            let registry = self.registry();
            let is_app = registry.app_of(instance).is_some();
            (is_app && !registry.is_hidden(instance)) || self.module_shows(instance)
        };
        if self.viewer().is_err() || !holder.as_ref().is_some_and(shown) {
            *holder = None;
        }
        let on = holder.is_some();
        if on == was {
            return;
        }
        let keys = if on {
            hotkeys(&lock(&self.keys))
        } else {
            Vec::new()
        };
        tracing::debug!(on, count = keys.len(), "the desk's hotkeys");
        self.ports.hotkeys.set(&keys);
    }
}

/// The keys of `commands` that have one.
fn hotkeys(commands: &[Contributed<Command>]) -> Vec<Hotkey> {
    commands
        .iter()
        .filter_map(|c| c.item.hotkey.clone())
        .collect()
}
