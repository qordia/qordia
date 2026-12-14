//! The team's defaults: where the desk's manifest says their file is, and what the file holds.

use std::collections::BTreeMap;

use qordia_core::Limit;
use qordia_types::manifest_v1::DeskTeam as TeamRecord;
use qordia_types::team_v1 as record;
use serde_json::{Map, Value};
use url::Url;

use crate::check::within;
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
    /// Their file, on this computer or the network.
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

/// Where the manifest's `record` says the team's defaults are, resolved against `base`.
pub(crate) fn team(
    record: Option<&TeamRecord>,
    base: &Base,
    issues: &mut Issues,
) -> Option<DeskTeam> {
    let record = record?;
    let fix = "give the file's SHA-512 hash in base64 after `sha512-`";
    let pin = |raw| parse_integrity(raw, "team.integrity".to_owned(), fix);
    let integrity = match record.integrity.as_deref().map(pin).transpose() {
        Ok(integrity) => integrity,
        Err(issue) => {
            issues.push(issue);
            return None;
        }
    };
    let url = issues.keep(base.resolve(&record.source, "team.source"))?;
    if url.path().ends_with('/') {
        let problem = format!("`{}` is a folder", record.source);
        let fix = "give the path or URL of the team's file, such as `./team.json`";
        issues.push(Issue::new("team.source", problem, fix));
        return None;
    }
    Some(DeskTeam { url, integrity })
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
