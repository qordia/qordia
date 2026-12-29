//! A settings page with `settings.manage`: every setting of the desk and key of its commands,
//! with where each comes from, and the user's own values and keys, unless policy locks them.

use std::sync::Arc;

use qordia_core::InstanceId;
use qordia_permissions::Command;
use qordia_types::ErrorCode;
use serde_json::{Value, json};

use crate::choosing::{heard, window};
use crate::commands::audit;
use crate::hotkeys::{hotkey, launcher};
use crate::locking::{desk_with_toasts, refused_by_policy};
use crate::settings::{changed, set};
use crate::support::{Answered, Desk};
use crate::theming::theme;

/// A module whose page shows the desk's settings.
pub(crate) fn settings_page() -> Value {
    json!({"id": "acme.settings", "version": "1.0.0", "engine": "*", "title": "Settings",
        "main": "index.js", "permissions": ["settings.manage"]})
}

/// The fixture desk, dark, with `acme.toasts`, whose `seconds` the desk sets to 9, the settings
/// page, `acme.audit` and `acme.launcher`, and what policy locks of `locked`: started.
fn desk(locked: &[&str]) -> (Desk, Vec<(String, InstanceId)>) {
    let others = [settings_page(), audit(), launcher()];
    desk_with_toasts(locked, Arc::default(), &others)
}

pub(crate) fn set_any(desk: &Desk, from: &InstanceId, setting: &str, value: &Value) -> Answered {
    let args = json!({ "setting": setting, "value": value });
    desk.call_module(from, Command::SetAnySetting, &args)
}

fn give_key(desk: &Desk, from: &InstanceId, command: &str, key: &Value) -> Answered {
    let args = json!({ "command": command, "key": key });
    desk.call_module(from, Command::SetShortcut, &args)
}

/// What a settings page lists of one setting or command: its id, its value or key, where that
/// comes from, and whether policy locks it.
type Row = (String, Value, String, bool);

fn row(id: &str, value: Value, from: &str, locked: bool) -> Row {
    (id.to_owned(), value, from.to_owned(), locked)
}

/// What `call` lists, each as `read` reads it.
fn listed(desk: &Desk, from: &InstanceId, call: Command, read: impl Fn(&Value) -> Row) -> Vec<Row> {
    let listed = desk.call_module(from, call, &json!({})).ok();
    listed.as_array().unwrap().iter().map(read).collect()
}

fn settings(desk: &Desk, from: &InstanceId) -> Vec<Row> {
    listed(desk, from, Command::ListSettings, |s| {
        let (id, from) = (s["id"].as_str().unwrap(), s["from"].as_str().unwrap());
        row(id, s["value"].clone(), from, s["locked"] == true)
    })
}

fn shortcuts(desk: &Desk, from: &InstanceId) -> Vec<Row> {
    listed(desk, from, Command::ListShortcuts, |s| {
        let command = &s["command"];
        let key = command.get("hotkey").cloned().unwrap_or(Value::Null);
        let (id, from) = (command["id"].as_str().unwrap(), s["from"].as_str().unwrap());
        row(id, key, from, s["locked"] == true)
    })
}

/// The settings of the desk whose new values `window` heard of in `heard`: each one's id, value
/// and where it comes from.
fn settings_heard(
    heard: &[(Value, Vec<InstanceId>)],
    window: &InstanceId,
) -> Vec<(Value, Value, Value)> {
    let to_window = heard.iter().filter(|(_, to)| to.contains(window));
    let events = to_window.map(|(event, _)| event.clone());
    let settings = events.filter(|event| event["type"] == "desk.settingChanged");
    let setting = |event: Value| {
        let s = &event["setting"];
        (s["id"].clone(), s["value"].clone(), s["from"].clone())
    };
    settings.map(setting).collect()
}

#[test]
fn a_settings_page_lists_every_setting() {
    let (desk, opened) = desk(&[]);
    let page = window(&opened, "acme.settings");
    let listed = desk
        .call_module(&page, Command::ListSettings, &json!({}))
        .ok();
    let listed = |id: &str| {
        let mut rows = listed.as_array().unwrap().iter();
        rows.find(|row| row["id"] == id).unwrap()
    };
    assert_eq!(
        listed("qordia.desk.locale")["module"],
        json!({ "id": "qordia.desk", "title": "Desk" })
    );
    assert_eq!(
        listed("qordia.desk.themeMode")["declaration"]["enum"],
        json!(["system", "light", "dark"])
    );
    assert_eq!(
        listed("acme.toasts.seconds")["module"],
        json!({ "id": "acme.toasts", "title": "Toasts" })
    );
    assert_eq!(listed("acme.toasts.seconds")["declaration"]["minimum"], 1);
    let before = [
        row("qordia.desk.channelBorder", json!(false), "default", false),
        row("qordia.desk.channelIcon", json!(true), "default", false),
        row("qordia.desk.channelName", json!(false), "default", false),
        row("qordia.desk.locale", json!("system"), "default", false),
        row("qordia.desk.snapDistance", json!(12), "default", false),
        row("qordia.desk.snapWindows", json!(true), "default", false),
        row("qordia.desk.tabChannels", json!(true), "default", false),
        row("qordia.desk.tabCloseButtons", json!(true), "default", false),
        row("qordia.desk.tabIcons", json!(true), "default", false),
        row("qordia.desk.tabs", json!(true), "default", false),
        row("qordia.desk.themeMode", json!("dark"), "desk", false),
        row("acme.toasts.place", json!("corner"), "default", false),
        row("acme.toasts.seconds", json!(9), "desk", false),
    ];
    assert_eq!(settings(&desk, &page), before);
}

#[test]
fn a_settings_page_gives_the_users_values_and_takes_them_back() {
    let (desk, opened) = desk(&[]);
    let page = window(&opened, "acme.settings");
    let toasts = window(&opened, "acme.toasts");
    let blotter = window(&opened, "blotter");
    assert!(
        set_any(&desk, &page, "acme.toasts.seconds", &json!(4))
            .ok()
            .is_null()
    );
    let told = heard(&desk);
    let to_toasts = told.iter().filter(|(_, to)| *to == [toasts.clone()]);
    let to_toasts: Vec<&Value> = to_toasts.map(|(event, _)| event).collect();
    assert_eq!(to_toasts, [&changed(4)], "the module hears of it");
    let seconds = (json!("acme.toasts.seconds"), json!(4), json!("user"));
    assert_eq!(settings_heard(&told, &page), [seconds]);
    assert!(
        set_any(&desk, &page, "qordia.desk.themeMode", &json!("light"))
            .ok()
            .is_null()
    );
    assert_eq!(theme(&desk, &blotter)["choice"], "light");
    set_any(&desk, &page, "qordia.desk.themeMode", &Value::Null).ok();
    assert_eq!(theme(&desk, &blotter)["choice"], "dark", "taken back");
    let modes: Vec<Value> = settings_heard(&heard(&desk), &page)
        .into_iter()
        .map(|s| s.2)
        .collect();
    assert_eq!(modes, [json!("user"), json!("desk")]);

    let unknown = set_any(&desk, &page, "acme.toasts.colour", &json!("red"));
    assert_eq!(unknown.refusal().code, ErrorCode::NotFound);
    let bad = set_any(&desk, &page, "acme.toasts.seconds", &json!(0));
    assert_eq!(bad.refusal().code, ErrorCode::InvalidInput);
}

#[test]
fn a_user_gives_a_command_a_key_another_command_does_not_have() {
    let (desk, opened) = desk(&[]);
    let page = window(&opened, "acme.settings");
    let before = [
        row("acme.audit.show", json!("Ctrl+Shift+A"), "module", false),
        row("acme.launcher.show", json!("Ctrl+Space"), "module", false),
    ];
    assert_eq!(shortcuts(&desk, &page), before);
    let taken = give_key(&desk, &page, "acme.audit.show", &json!("ctrl+space"));
    let refusal = taken.refusal();
    assert_eq!(refusal.code, ErrorCode::Conflict);
    assert_eq!(refusal.details["command"], "acme.launcher.show");
    let own = give_key(&desk, &page, "acme.audit.show", &json!("Ctrl+Shift+A"));
    assert!(own.ok().is_null(), "its own key is not another's");

    give_key(&desk, &page, "acme.audit.show", &json!("alt+a")).ok();
    let after = [
        row("acme.audit.show", json!("Alt+A"), "user", false),
        row("acme.launcher.show", json!("Ctrl+Space"), "module", false),
    ];
    assert_eq!(shortcuts(&desk, &page), after);
    desk.runtime.press(&hotkey("Alt+A"));
    assert_eq!(desk.notifier.take()[0].0, "Show audit log");
    // Its own key is free, until the launcher takes it.
    give_key(&desk, &page, "acme.launcher.show", &json!("Ctrl+Shift+A")).ok();
    let back = give_key(&desk, &page, "acme.audit.show", &Value::Null);
    let refusal = back.refusal();
    assert_eq!(
        refusal.details["command"], "acme.launcher.show",
        "it would have no key"
    );
    give_key(&desk, &page, "acme.launcher.show", &Value::Null).ok();
    give_key(&desk, &page, "acme.audit.show", &Value::Null).ok();
    assert_eq!(shortcuts(&desk, &page), before, "taken back");

    let bad = give_key(&desk, &page, "acme.audit.show", &json!("Ctrl+"));
    assert_eq!(bad.refusal().code, ErrorCode::InvalidInput);
    let unknown = give_key(&desk, &page, "acme.audit.hide", &json!("Alt+H"));
    assert_eq!(unknown.refusal().code, ErrorCode::NotFound);
}

#[test]
fn what_policy_locks_shows_as_locked_and_the_user_cannot_change_it() {
    let locked = [
        "qordia.desk.snapWindows",
        "qordia.desk.tabs",
        "qordia.desk.themeMode",
        "acme.toasts.seconds",
        "acme.launcher.show",
    ];
    let (desk, opened) = desk(&locked);
    let page = window(&opened, "acme.settings");
    let listed = settings(&desk, &page).into_iter();
    let shown: Vec<String> = listed.filter(|row| row.3).map(|row| row.0).collect();
    assert_eq!(shown, locked[..4]);
    for (id, value) in [
        ("qordia.desk.snapWindows", json!(false)),
        ("qordia.desk.tabs", json!(false)),
        ("qordia.desk.themeMode", json!("light")),
        ("acme.toasts.seconds", Value::Null),
    ] {
        refused_by_policy(&set_any(&desk, &page, id, &value), id);
    }
    let keys = shortcuts(&desk, &page);
    assert_eq!(
        keys[1],
        row("acme.launcher.show", json!("Ctrl+Space"), "module", true)
    );
    let key = give_key(&desk, &page, "acme.launcher.show", &json!("Alt+L"));
    refused_by_policy(&key, "acme.launcher.show");
    let taken = give_key(&desk, &page, "acme.audit.show", &json!("Ctrl+Space"));
    assert_eq!(
        taken.refusal().code,
        ErrorCode::Conflict,
        "a locked command's key counts too"
    );
}

#[test]
fn only_pages_with_settings_manage_see_or_change_the_desks_settings() {
    let (desk, opened) = desk(&[]);
    let toasts = window(&opened, "acme.toasts");
    let listed = desk.call_module(&toasts, Command::ListSettings, &json!({}));
    assert_eq!(listed.refusal().code, ErrorCode::PermissionDenied);
    let blotter = window(&opened, "blotter");
    let refused = desk.call(&blotter, Command::SetAnySetting, &json!({}));
    assert_eq!(refused.refusal().code, ErrorCode::PermissionDenied);
    let page = window(&opened, "acme.settings");
    set(&desk, &toasts, "seconds", &json!(3)).ok();
    let told = heard(&desk);
    assert_eq!(settings_heard(&told, &page).len(), 1);
    assert!(
        settings_heard(&told, &toasts).is_empty(),
        "nor hear of them"
    );
}
