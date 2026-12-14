//! The team's defaults over the desk's: values for settings, and keys for commands.

use std::collections::BTreeMap;

use qordia_manifest::{Hotkey, Issue, TeamDefaults, key_path};
use serde_json::Value;

use super::Registry;
use crate::keys::{self, Clash};
use crate::settings::check_value;

impl Registry {
    /// Keeps the team's values for settings, and gives commands the team's keys before the desk's
    /// and their own, each over those of any team's defaults added before. Returns what it leaves
    /// out, at its path in the team's file: a value for a setting no module declares, or one the
    /// setting does not allow; a key for no command, or one another of the file's keys has; and a
    /// key that a command had, which the file gives another.
    pub fn add_team(&mut self, team: &TeamDefaults) -> Vec<Issue> {
        let mut issues = Vec::new();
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
        if over.is_empty() {
            return issues;
        }
        let clash = &mut |clash: Clash<'_>| issues.extend(team_clash(&clash, over));
        self.team_keys.insert(0, over.clone());
        let layers: Vec<_> = self.team_keys.iter().collect();
        self.commands = keys::commands(&self.modules, &layers, clash);
        issues
    }

    /// Checks the team's `value` for the setting `id`.
    fn team_value(&self, id: &str, value: &Value) -> Result<(), Issue> {
        let at = key_path("settings", id);
        let Some(declared) = self.declaration(id) else {
            let problem = "no module of the desk declares the setting";
            let fix = "use the id of a setting, the module's id, a `.` and its name, such as `qordia.dock.position`";
            return Err(Issue::new(at, problem, fix));
        };
        check_value(declared.setting, value)
            .map_err(|problem| Issue::new(at, problem, "give a value the setting allows"))
    }
}

/// What the team's keys `over` do wrong in `clash`, if the team's file is the cause: the team
/// gives a key another of its keys has, or takes the desk's key, or a module's, from a command.
fn team_clash(clash: &Clash<'_>, over: &BTreeMap<String, Hotkey>) -> Option<Issue> {
    let (holder, held) = clash.holder;
    if clash.over && over.get(clash.command) == Some(clash.wanted) {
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
