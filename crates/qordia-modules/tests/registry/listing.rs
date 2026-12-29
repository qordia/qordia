//! Every setting and key of the desk, as a settings page lists them: the value or key, and where
//! it comes from.

use std::collections::BTreeMap;

use qordia_manifest::TeamDefaults;
use qordia_modules::{Declared, Lock, Locks, Registry, Source};
use serde_json::{Value, json};

use super::{build, commands, desk_keys, listed, toasts};

/// The registry of `acme.toasts`, whose `seconds` the desk sets and policy locks, and whose `position` the
/// team sets, and of `acme.audit`.
fn with_settings() -> Registry {
    let mut toasts = toasts();
    toasts.entry.settings = serde_json::Map::from_iter([("seconds".to_owned(), json!(8))]);
    let view = json!({"contributes": {"settings": {
        "view.mode": {"type": "string", "default": "list", "enum": ["list", "grid"]}
    }}});
    let (mut registry, _) = build(vec![toasts, listed("acme.audit", &view)]);
    let team = TeamDefaults {
        settings: BTreeMap::from([("acme.toasts.position".to_owned(), json!("left"))]),
        ..TeamDefaults::default()
    };
    assert_eq!(registry.add_team(&team), []);
    registry.set_locks(Locks::new(vec![
        Lock::parse("acme.toasts.seconds").unwrap(),
    ]));
    registry
}

#[test]
fn every_setting_is_listed() {
    let registry = with_settings();
    let declared = registry.declarations();
    let ids: Vec<String> = declared.iter().map(Declared::id).collect();
    let order = [
        "qordia.desk.channelBorder",
        "qordia.desk.channelIcon",
        "qordia.desk.channelName",
        "qordia.desk.locale",
        "qordia.desk.snapDistance",
        "qordia.desk.snapWindows",
        "qordia.desk.tabChannels",
        "qordia.desk.tabCloseButtons",
        "qordia.desk.tabIcons",
        "qordia.desk.tabs",
        "qordia.desk.themeMode",
        "acme.toasts.position",
        "acme.toasts.seconds",
        "acme.audit.view.mode",
    ];
    assert_eq!(ids, order, "the desk's own, then each module's by name");
    for each in &declared {
        assert_eq!(registry.declaration(&each.id()).as_ref(), Some(each));
    }
    assert_eq!(registry.declaration("qordia.desk.nothing"), None);
    assert_eq!(registry.declaration("acme.toasts"), None);
}

#[test]
fn a_setting_has_a_value_that_comes_from_the_first_who_gives_one() {
    let registry = with_settings();
    let position = "acme.toasts.position";
    let value = |id: &str, user: Option<Value>| {
        let light = json!("light");
        registry.valued(
            &registry.declaration(id).unwrap(),
            user.as_ref(),
            Some(&light),
        )
    };
    assert_eq!(
        value("qordia.desk.themeMode", None),
        (json!("light"), Source::Desk)
    );
    assert_eq!(
        value("qordia.desk.themeMode", Some(json!("dark"))),
        (json!("dark"), Source::User)
    );
    assert_eq!(value(position, None), (json!("left"), Source::Team));
    assert_eq!(
        value(position, Some(json!("top"))),
        (json!("top"), Source::User)
    );
    assert_eq!(
        value(position, Some(json!("up"))),
        (json!("left"), Source::Team)
    );
    let locked = value("acme.toasts.seconds", Some(json!(3)));
    assert_eq!(locked, (json!(8), Source::Desk), "as policy locks it");
    assert_eq!(
        value("acme.audit.view.mode", None),
        (json!("list"), Source::Declared)
    );
}

#[test]
fn each_commands_key_says_where_it_comes_from() {
    let declared = [
        ("open", Some("Ctrl+K")),
        ("find", Some("Alt+F")),
        ("last", Some("Alt+L")),
        ("none", None),
        ("copy", Some("Ctrl+C")),
    ];
    let mut module = listed("acme.one", &commands(&declared, "acme.one"));
    module.entry.hotkeys = desk_keys(&[("acme.one.copy", "Alt+C")]);
    let (mut registry, _) = build(vec![module]);
    let team = TeamDefaults {
        hotkeys: desk_keys(&[("acme.one.find", "Alt+T")]),
        ..TeamDefaults::default()
    };
    assert_eq!(registry.add_team(&team), []);
    registry.set_locks(Locks::new(vec![Lock::parse("acme.one.last").unwrap()]));
    let user = desk_keys(&[("acme.one.open", "Alt+U"), ("acme.one.last", "Alt+X")]);

    let listed = registry.shortcuts(&user);
    let each = listed.iter().map(|shortcut| {
        let key = shortcut
            .command
            .item
            .hotkey
            .as_ref()
            .map(ToString::to_string);
        (key, shortcut.from, shortcut.locked)
    });
    let own = |raw: &str| Some(raw.to_owned());
    let expected = [
        (own("Alt+U"), Source::User, false),
        (own("Alt+T"), Source::Team, false),
        (own("Alt+L"), Source::Declared, true),
        (None, Source::Declared, false),
        (own("Alt+C"), Source::Desk, false),
    ];
    assert_eq!(each.collect::<Vec<_>>(), expected);
}
