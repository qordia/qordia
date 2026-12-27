//! The keys that run the desk's commands: a command's own, the desk's for it, or one from the
//! layers put over both, such as the team's and the user's, without two commands sharing one.

use std::collections::BTreeMap;

use qordia_manifest::Hotkey;

use crate::contributions::Command;
use crate::id::ModuleId;
use crate::registry::{Contributed, Loaded, Problem};

/// A key a command wants that another command has.
pub(crate) struct Clash<'a> {
    /// The module of the command.
    pub(crate) module: &'a ModuleId,
    /// The command's id.
    pub(crate) command: &'a str,
    /// The key it wants.
    pub(crate) wanted: &'a Hotkey,
    /// Whether it wants the key from a layer put over the desk's.
    pub(crate) over: bool,
    /// The command that has the key, and its key, which overlaps.
    pub(crate) holder: (&'a str, &'a Hotkey),
}

/// Every command, in the desk's order, with the key that runs it: the first of the `layers`
/// that has one for it, highest first, else the desk's, else its own. Each layer's keys go before
/// those of the layers below, in the desk's order; a key that overlaps one already given is left
/// out, the command falls back to its next key, and `clash` hears of it.
pub(crate) fn commands<'a>(
    modules: &[Loaded],
    layers: impl IntoIterator<Item = &'a BTreeMap<String, Hotkey>>,
    clash: &mut impl FnMut(Clash<'_>),
) -> Vec<Contributed<Command>> {
    let mut commands = Vec::new();
    let mut theirs = Vec::new();
    for loaded in modules {
        for command in &loaded.module.contributes.commands {
            let desk = loaded.entry.hotkeys.get(&command.id);
            theirs.push(desk.or(command.hotkey.as_ref()).cloned());
            let item = Command {
                hotkey: None,
                ..command.clone()
            };
            let module = loaded.module.id.clone();
            commands.push(Contributed { module, item });
        }
    }
    for layer in layers {
        let put = commands.iter().map(|c| layer.get(&c.item.id).cloned());
        let put: Vec<Option<Hotkey>> = put.collect();
        give(&mut commands, put, true, clash);
    }
    give(&mut commands, theirs, false, clash);
    commands
}

/// Gives each command still without a key its `wanted` one, unless another command has one that
/// overlaps it.
fn give(
    commands: &mut [Contributed<Command>],
    wanted: Vec<Option<Hotkey>>,
    over: bool,
    clash: &mut impl FnMut(Clash<'_>),
) {
    debug_assert_eq!(commands.len(), wanted.len());
    for (at, wanted) in wanted.into_iter().enumerate() {
        let Some(wanted) = wanted else { continue };
        let Some(command) = commands.get(at).filter(|c| c.item.hotkey.is_none()) else {
            continue;
        };
        if let Some(holder) = key_holder(commands, &wanted, &command.item.id) {
            let held = holder.item.hotkey.as_ref();
            clash(Clash {
                module: &command.module,
                command: &command.item.id,
                wanted: &wanted,
                over,
                holder: (&holder.item.id, held.unwrap_or(&wanted)),
            });
        } else if let Some(command) = commands.get_mut(at) {
            command.item.hotkey = Some(wanted);
        }
    }
}

/// The command of `commands` other than `command` whose key overlaps `hotkey`, if any.
#[must_use]
pub fn key_holder<'a>(
    commands: &'a [Contributed<Command>],
    hotkey: &Hotkey,
    command: &str,
) -> Option<&'a Contributed<Command>> {
    commands.iter().find(|c| {
        c.item.id != command && c.item.hotkey.as_ref().is_some_and(|h| h.overlaps(hotkey))
    })
}

/// The problem with a key the desk gives a command, or the command's own.
pub(crate) fn desk_clash(clash: &Clash<'_>) -> Problem {
    let (command, wanted, holder) = (clash.command, clash.wanted, clash.holder.0);
    let problem = format!("`{wanted}` for `{command}` is already the key of `{holder}`");
    let fix = format!("set another key for `{command}` in the desk's `hotkeys` for the module");
    Problem::new(clash.module, problem, fix)
}

/// Reports each of the desk's keys for a command, and icons for a dock item, that the module does
/// not have.
pub(crate) fn unknown_ids(modules: &[Loaded], problems: &mut Vec<Problem>) {
    for Loaded { module, entry, .. } in modules {
        let (commands, items) = (&module.contributes.commands, &module.contributes.dock_items);
        let (keys, icons) = (entry.hotkeys.keys(), entry.icons.keys());
        let keys = keys.filter(|id| !commands.iter().any(|c| c.id == **id));
        let keys = keys.map(|id| (id, "command", "hotkey"));
        let icons = icons.filter(|id| !items.iter().any(|d| d.id == **id));
        let icons = icons.map(|id| (id, "dock item", "icon"));
        for (id, kind, given) in keys.chain(icons) {
            let problem = format!("it has no {kind} `{id}` for the desk's {given}");
            let fix = format!("use the id of one of its {kind}s");
            problems.push(Problem::new(&module.id, problem, fix));
        }
    }
}
