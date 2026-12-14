//! The team's defaults: where the desk's manifest says their file is, and what the file holds.

use std::collections::BTreeMap;

use qordia_core::Limit;
use qordia_types::manifest_v1::{DeskTeam as TeamRecord, Roles};
use qordia_types::team_v1 as record;
use serde_json::{Map, Value};
use url::Url;

use crate::auth::all_granted;
use crate::check::{key_path, within};
use crate::decode::decode;
use crate::error::{Issue, Issues, ManifestError};
use crate::hotkey::Hotkey;
use crate::integrity::Integrity;
use crate::location::Base;
use crate::modules::{hotkeys, parse_integrity};

/// The schema of the file, which fixes point to.
const SCHEMA: &str = "schemas/team.v1.json";

/// Where the team's defaults are, as the desk's manifest says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeskTeam {
    /// Those for everyone.
    pub file: TeamFile,
    /// Those for users with a role, by its name.
    pub roles: BTreeMap<String, TeamFile>,
}

/// Where a file of the team's defaults is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TeamFile {
    /// The file, on this computer or the network.
    pub url: Url,
    /// What the file hashes to, when the manifest pins it.
    pub integrity: Option<Integrity>,
}

/// A team's defaults, from their file. The desk checks the ids against its modules.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TeamDefaults {
    /// Values for settings, by id, such as `qordia.dock.position`.
    pub settings: BTreeMap<String, Value>,
    /// Keys for commands, by id.
    pub hotkeys: BTreeMap<String, Hotkey>,
    /// Tokens over the theme, in every mode: a token document of the design tokens format, which
    /// the runtime reads with the theme.
    pub theme: Map<String, Value>,
}

/// Where the manifest's `record` says the team's defaults are, resolved against `base`, for
/// everyone and for some of the roles `granted`.
pub(crate) fn team(
    record: Option<&TeamRecord>,
    granted: Option<&Roles>,
    base: &Base,
    issues: &mut Issues,
) -> Option<DeskTeam> {
    let record = record?;
    let named = record.roles.keys().cloned().collect::<Vec<_>>();
    let known = all_granted(&named, "team.roles", granted, issues);
    let mut roles = BTreeMap::new();
    for (role, it) in record
        .roles
        .iter()
        .filter(|(role, _)| known.contains(*role))
    {
        let at = key_path("team.roles", role);
        let file = team_file(&it.source, it.integrity.as_deref(), &at, base, issues);
        roles.extend(file.map(|file| (role.clone(), file)));
    }
    let integrity = record.integrity.as_deref();
    let file = team_file(&record.source, integrity, "team", base, issues)?;
    Some(DeskTeam { file, roles })
}

/// The file at `source`, pinned by `integrity`, that the manifest names at `at`.
fn team_file(
    source: &str,
    integrity: Option<&str>,
    at: &str,
    base: &Base,
    issues: &mut Issues,
) -> Option<TeamFile> {
    let fix = "give the file's SHA-512 hash in base64 after `sha512-`";
    let pin = |raw| parse_integrity(raw, format!("{at}.integrity"), fix);
    let integrity = issues.keep(integrity.map(pin).transpose())?;
    let path = format!("{at}.source");
    let url = issues.keep(base.resolve(source, &path))?;
    if url.path().ends_with('/') {
        let problem = format!("`{source}` is a folder");
        let fix = "give the path or URL of the team's file, such as `./team.json`";
        issues.push(Issue::new(path, problem, fix));
        return None;
    }
    Some(TeamFile { url, integrity })
}

/// Parses and checks a file of a team's defaults. `bytes` is UTF-8, with or without a
/// byte-order mark.
///
/// # Errors
///
/// [`ManifestError`] listing what is wrong: too large, not UTF-8, invalid JSON, not of the
/// schema's shape, too many entries, or a key that cannot be pressed.
pub fn parse_team(bytes: &[u8]) -> Result<TeamDefaults, ManifestError> {
    let record: record::TeamDefaults = decode(bytes, SCHEMA)?;
    let mut issues = Issues::default();
    let fix = "set only what the team needs over the desk's own";
    let limit = Limit::TeamEntries;
    within("settings", record.settings.len(), limit, fix, &mut issues);
    within("hotkeys", record.hotkeys.len(), limit, fix, &mut issues);
    let hotkeys = hotkeys(&record.hotkeys, "hotkeys", &mut issues);
    issues.finish(Some(TeamDefaults {
        settings: record.settings.into_iter().collect(),
        hotkeys,
        theme: record.theme,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_teams_file_gives_settings_keys_and_tokens() {
        let team = parse_team(
            br#"{"settings": {"qordia.dock.position": "top"},
                "hotkeys": {"qordia.launcher.show": "ctrl+alt+space"},
                "theme": {"color": {}}}"#,
        )
        .unwrap();
        assert_eq!(team.settings["qordia.dock.position"], "top");
        let key = Hotkey::parse("Ctrl+Alt+Space", "k").unwrap();
        assert_eq!(team.hotkeys["qordia.launcher.show"], key);
        assert!(team.theme.contains_key("color"));
        assert_eq!(parse_team(b"{}").unwrap(), TeamDefaults::default());
    }

    /// Where the first problem of the team's file `json` is.
    fn wrong(json: &str) -> String {
        let error = parse_team(json.as_bytes()).unwrap_err();
        error.issues().first().unwrap().path.clone()
    }

    #[test]
    fn a_teams_file_says_what_is_wrong_where() {
        assert_eq!(wrong(r#"{"hotkeys": {"a.b": "K"}}"#), "hotkeys[\"a.b\"]");
        assert_eq!(wrong(r#"{"layouts": {}}"#), "layouts");
    }

    #[test]
    #[cfg_attr(miri, ignore = "4097 settings, slow under Miri; the test step runs it")]
    fn a_teams_file_has_a_largest_number_of_settings() {
        let many: Map<String, Value> = (0..=Limit::TeamEntries.max())
            .map(|i| (format!("acme.toasts.s{i}"), Value::Bool(true)))
            .collect();
        let json = serde_json::json!({ "settings": many }).to_string();
        assert_eq!(wrong(&json), "settings");
    }
}
