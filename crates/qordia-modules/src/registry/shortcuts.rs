//! The keys that run the desk's commands for a user, and where each comes from.

use std::collections::BTreeMap;

use qordia_manifest::Hotkey;

use super::settings::Source;
use super::{Contributed, Registry};
use crate::contributions::Command;
use crate::keys;

/// A command, with the key that runs it for a user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shortcut {
    /// The command, with its key.
    pub command: Contributed<Command>,
    /// Where its key comes from: for a command without one, [`Source::Declared`].
    pub from: Source,
    /// Whether policy locks its key.
    pub locked: bool,
}

impl Registry {
    /// Every command, in the desk's order, with the key that runs it for a user whose own keys are
    /// `user`, by command id: the user's, else as [`Self::commands`] has it. A command policy
    /// locks keeps its key; then a user's key goes before the team's, the desk's and the commands'
    /// own, and one that another command has already is left out.
    #[must_use]
    pub fn shortcuts(&self, user: &BTreeMap<String, Hotkey>) -> Vec<Shortcut> {
        let locked = self.commands.iter().filter(|c| self.is_locked(&c.item.id));
        let locked = locked.filter_map(|c| Some((c.item.id.clone(), c.item.hotkey.clone()?)));
        let locked: BTreeMap<String, Hotkey> = locked.collect();
        let unlocked = user.iter().filter(|(command, _)| !self.is_locked(command));
        let unlocked: BTreeMap<String, Hotkey> =
            unlocked.map(|(c, k)| (c.clone(), k.clone())).collect();
        let over = [&locked, &unlocked].into_iter();
        let layers: Vec<_> = over.chain(&self.team_keys).collect();
        let commands = keys::commands(&self.modules, &layers, &mut |_| {});
        let shortcut = |command: Contributed<Command>| {
            let locked = self.is_locked(&command.item.id);
            let from = self.key_source(&command, (!locked).then_some(user));
            Shortcut {
                command,
                from,
                locked,
            }
        };
        commands.into_iter().map(shortcut).collect()
    }

    /// The commands of [`Self::shortcuts`], with their keys.
    #[must_use]
    pub fn keyed(&self, user: &BTreeMap<String, Hotkey>) -> Vec<Contributed<Command>> {
        let shortcuts = self.shortcuts(user).into_iter();
        shortcuts.map(|shortcut| shortcut.command).collect()
    }

    /// Where the key of `command` comes from: the first of the `user`'s keys, the team's and the
    /// desk's that gives it this key.
    fn key_source(
        &self,
        command: &Contributed<Command>,
        user: Option<&BTreeMap<String, Hotkey>>,
    ) -> Source {
        let (id, key) = (&command.item.id, command.item.hotkey.as_ref());
        let gives = |layer: Option<&Hotkey>| key.is_some() && layer == key;
        let desk = self.module(&command.module);
        let desk = desk.and_then(|loaded| loaded.entry.hotkeys.get(id));
        if gives(user.and_then(|user| user.get(id))) {
            Source::User
        } else if self.team_keys.iter().any(|keys| gives(keys.get(id))) {
            Source::Team
        } else if gives(desk) {
            Source::Desk
        } else {
            Source::Declared
        }
    }
}
