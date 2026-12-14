//! The team's defaults over the desk's: values for settings, and keys for commands.

use std::collections::BTreeMap;

use proptest::prelude::*;
use qordia_manifest::{Hotkey, TeamDefaults};
use qordia_modules::{Lock, Locks, THEME_MODE};
use serde_json::json;

use super::{build, commands, desk_keys, id, keys_of, keys_team, listed, toasts, value};

#[test]
fn the_teams_values_come_between_the_users_and_the_desks() {
    let mut module = toasts();
    module.entry.settings = serde_json::Map::from_iter([("seconds".to_owned(), json!(8))]);
    let (mut registry, _) = build(vec![module]);
    let team = TeamDefaults {
        settings: [
            ("acme.toasts.seconds", json!(6)),
            ("acme.toasts.position", json!("bottom")),
            ("acme.toasts.colour", json!("red")),
            ("qordia.desk.themeMode", json!("dark")),
        ]
        .map(|(id, value)| (id.to_owned(), value))
        .into(),
        ..TeamDefaults::default()
    };
    let issues = registry.add_team(&team);
    let paths: Vec<&str> = issues.iter().map(|issue| issue.path.as_str()).collect();
    let left_out = [
        "settings[\"acme.toasts.colour\"]",
        "settings[\"acme.toasts.position\"]",
    ];
    assert_eq!(paths, left_out);
    let toasts = id("acme.toasts");
    let seconds = |user| value(&registry, &toasts, "seconds", user);
    assert_eq!(seconds(None), Some(json!(6)), "the team's over the desk's");
    assert_eq!(
        seconds(Some(&json!(3))),
        Some(json!(3)),
        "the user's over it"
    );
    let position = value(&registry, &toasts, "position", None);
    assert_eq!(
        position,
        Some(json!("top")),
        "a value it does not allow is left out"
    );

    let theme_mode = registry.own(THEME_MODE).unwrap();
    let light = json!("light");
    let mode =
        |user: Option<&serde_json::Value>| Some(registry.valued(&theme_mode, user, Some(&light)).0);
    assert_eq!(
        mode(None),
        Some(json!("dark")),
        "the team's over the manifest's"
    );
    assert_eq!(mode(Some(&json!("system"))), Some(json!("system")));
    assert_eq!(
        mode(Some(&json!("blue"))),
        Some(json!("dark")),
        "past a value no mode"
    );

    registry.set_locks(Locks::new(vec![
        Lock::parse("acme.toasts.seconds").unwrap(),
    ]));
    let locked = value(&registry, &toasts, "seconds", Some(&json!(3)));
    assert_eq!(locked, Some(json!(6)), "the team's, as policy locks it");
}

#[test]
fn the_teams_keys_go_before_the_desks_and_the_commands_own() {
    let declared = [
        ("open", Some("Ctrl+K")),
        ("other", None),
        ("find", Some("Alt+F")),
        ("copy", None),
        ("last", Some("Alt+L")),
    ];
    let (mut registry, _) = build(vec![listed("acme.one", &commands(&declared, "acme.one"))]);
    let team = keys_team(&[
        ("acme.one.open", "Alt+F"),
        ("acme.one.find", "CmdOrCtrl+K"),
        ("acme.one.other", "Alt+L"),
        ("acme.one.copy", "Alt+L"),
        ("acme.one.gone", "Alt+G"),
    ]);
    let issues = registry.add_team(&team);
    let found: Vec<(&str, &str)> = issues
        .iter()
        .map(|issue| (issue.path.as_str(), issue.problem.as_str()))
        .collect();
    assert_eq!(
        found,
        [
            (
                "hotkeys[\"acme.one.gone\"]",
                "no module of the desk has the command"
            ),
            (
                "hotkeys[\"acme.one.copy\"]",
                "`Alt+L` is already the key of `acme.one.other`"
            ),
            (
                "hotkeys[\"acme.one.other\"]",
                "`Alt+L` was the key of `acme.one.last`, which now has none"
            ),
        ]
    );
    let own = |raw: &str| Some(raw.to_owned());
    // In the desk's order: open, other, find, copy, last.
    let swapped = [own("Alt+F"), own("Alt+L"), own("CmdOrCtrl+K"), None, None];
    assert_eq!(keys_of(registry.commands()), swapped);

    let role = keys_team(&[("acme.one.copy", "Alt+L"), ("acme.one.open", "Alt+O")]);
    let issues = registry.add_team(&role);
    let taken: Vec<&str> = issues.iter().map(|issue| issue.problem.as_str()).collect();
    assert_eq!(
        taken,
        [
            "`Alt+L` was the key of `acme.one.other`, which now has none",
            "`Alt+L` was the key of `acme.one.last`, which now has none",
        ],
        "the team's for everyone, and the module's own"
    );
    let over = [own("Alt+O"), None, own("CmdOrCtrl+K"), own("Alt+L"), None];
    assert_eq!(
        keys_of(registry.commands()),
        over,
        "the last added goes first"
    );
}

const KEYS: [&str; 5] = ["Ctrl+K", "CmdOrCtrl+K", "Meta+K", "Alt+F", "Alt+L"];

proptest! {
    #[test]
    fn no_two_commands_share_a_key_and_each_of_the_teams_keys_applies_or_is_reported(
        own in proptest::collection::vec(proptest::option::of(0..KEYS.len()), 1..6),
        team in proptest::collection::btree_map(0_usize..6, 0..KEYS.len(), 0..6),
    ) {
        let declared: Vec<(String, Option<&str>)> =
            own.iter().enumerate().map(|(n, key)| (format!("c{n}"), key.map(|k| KEYS[k]))).collect();
        let declared: Vec<(&str, Option<&str>)> = declared.iter().map(|(n, k)| (n.as_str(), *k)).collect();
        let (mut registry, _) = build(vec![listed("acme.one", &commands(&declared, "acme.one"))]);
        let team: Vec<(String, &str)> = team.iter().map(|(n, k)| (format!("acme.one.c{n}"), KEYS[*k])).collect();
        let team: Vec<(&str, &str)> = team.iter().map(|(c, k)| (c.as_str(), *k)).collect();
        let issues = registry.add_team(&keys_team(&team));
        let keyed: Vec<&Hotkey> = registry.commands().iter().filter_map(|c| c.item.hotkey.as_ref()).collect();
        for (n, key) in keyed.iter().enumerate() {
            prop_assert!(keyed[n + 1..].iter().all(|other| !key.overlaps(other)), "{keyed:?}");
        }
        let wanted: BTreeMap<String, Hotkey> = desk_keys(&team);
        for (command, key) in &wanted {
            let applied = registry.command(command).is_some_and(|c| c.item.hotkey.as_ref() == Some(key));
            let at = format!("hotkeys[\"{command}\"]");
            prop_assert!(applied || issues.iter().any(|issue| issue.path == at), "{command}: {issues:?}");
        }
    }
}

#[test]
fn a_users_keys_go_before_the_teams_unless_policy_locks_the_command() {
    let declared = [
        ("open", Some("Ctrl+K")),
        ("find", Some("Alt+F")),
        ("last", Some("Alt+L")),
    ];
    let (mut registry, _) = build(vec![listed("acme.one", &commands(&declared, "acme.one"))]);
    assert_eq!(
        registry.add_team(&keys_team(&[("acme.one.open", "Alt+O")])),
        []
    );
    let user = desk_keys(&[
        ("acme.one.open", "Alt+U"),
        ("acme.one.find", "Alt+O"),
        ("acme.one.last", "Ctrl+K"),
    ]);
    let own = |raw: &str| Some(raw.to_owned());
    assert_eq!(
        keys_of(&registry.keyed(&user)),
        [own("Alt+U"), own("Alt+O"), own("Ctrl+K")],
        "free once the user moves theirs"
    );
    assert_eq!(
        registry.keyed(&BTreeMap::new()),
        registry.commands(),
        "as the team has them"
    );

    // The user's key for `find` is the one the team gives `open`.
    let locks = ["acme.one.open", "acme.one.last"].map(|raw| Lock::parse(raw).unwrap());
    registry.set_locks(Locks::new(locks.to_vec()));
    assert_eq!(
        keys_of(&registry.keyed(&user)),
        [own("Alt+O"), own("Alt+F"), own("Alt+L")],
        "a command policy locks keeps its key"
    );
}
