//! The team's defaults over the desk's: values for settings, and keys for commands.

use std::collections::BTreeMap;

use qordia_manifest::{Hotkey, Issue, TeamDefaults, key_path};
use qordia_types::module_manifest_v1::Setting;
use serde_json::Value;

use super::Registry;
use crate::desk::own_declaration;
use crate::id::DESK_ID;
use crate::keys::{self, Clash};
use crate::settings::check_value;

impl Registry {
    /// Keeps the team's values for settings, and gives commands the team's keys before the desk's
    /// and their own, in place of any team's before. Returns what it leaves out, at its path in
    /// the team's file: a value for a setting no module declares, or one the setting does not
    /// allow; a key for no command, or one another of the team's keys has; and a key the desk or
    /// a module gives a command that the team gives another.
    pub fn set_team(&mut self, team: &TeamDefaults) -> Vec<Issue> {
        let mut issues = Vec::new();
        self.team = BTreeMap::new();
        for (id, value) in &team.settings {
            match self.team_value(id, value) {
                Ok(()) => drop(self.team.insert(id.clone(), value.clone())),
                Err(issue) => issues.push(issue),
            }
        }
        let over = &team.hotkeys;
        for command in over.keys().filter(|id| self.command(id).is_none()) {
            let fix = "use the id of a command of one of the desk's modules";
            let at = key_path("hotkeys", command);
            issues.push(Issue::new(at, "no module of the desk has the command", fix));
        }
        let clash = &mut |clash: Clash<'_>| issues.extend(team_clash(&clash, over));
        self.commands = keys::commands(&self.modules, &[over], clash);
        self.team_keys.clone_from(over);
        issues
    }

    /// Checks the team's `value` for the setting `id`.
    fn team_value(&self, id: &str, value: &Value) -> Result<(), Issue> {
        let at = key_path("settings", id);
        let Some(setting) = self.declaration(id) else {
            let problem = "no module of the desk declares the setting";
            let fix = "use the id of a setting, the module's id, a `.` and its name, such as `qordia.dock.position`";
            return Err(Issue::new(at, problem, fix));
        };
        check_value(setting, value)
            .map_err(|problem| Issue::new(at, problem, "give a value the setting allows"))
    }

    /// The declaration of the setting `id`: a module's, or the runtime's own.
    fn declaration(&self, id: &str) -> Option<&Setting> {
        let name = |module: &str| id.strip_prefix(module)?.strip_prefix('.');
        if let Some(name) = name(DESK_ID) {
            return own_declaration(name);
        }
        let mut modules = self.modules.iter();
        modules.find_map(|loaded| {
            let settings = &loaded.module.contributes.settings;
            settings.get(name(loaded.module.id.as_str())?)
        })
    }
}

/// What the team's keys `over` do wrong in `clash`, if the team's file is the cause: the team
/// gives a key another of its keys has, or takes the desk's key, or a module's, from a command.
fn team_clash(clash: &Clash<'_>, over: &BTreeMap<String, Hotkey>) -> Option<Issue> {
    let (holder, held) = clash.holder;
    if clash.over {
        let problem = format!("`{}` is already the key of `{holder}`", clash.wanted);
        let at = key_path("hotkeys", clash.command);
        return Some(Issue::new(at, problem, "give the command another key"));
    }
    if over.get(holder) != Some(held) {
        return None;
    }
    let command = clash.command;
    let problem = format!("`{held}` was the key of `{command}`, which now has none");
    let fix = format!("give `{command}` a key in the team's `hotkeys` too");
    Some(Issue::new(key_path("hotkeys", holder), problem, fix))
}
