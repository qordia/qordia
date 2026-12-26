//! Acceptance: only a page with `settings.manage` sees and changes the desk's settings and the
//! keys of its commands, and what machine policy locks shows as locked and stays as it is.

use qordia_modules::{Lock, Locks};
use serde_json::{Value, json};

use super::{
    CHART, NEWS, assert_denied, desk, desk_locking, dock_label, invoke, label, module_page,
};

const LIST_SETTINGS: &str = "plugin:qordia|list_settings";
const SET_ANY: &str = "plugin:qordia|set_any_setting";
const LIST_SHORTCUTS: &str = "plugin:qordia|list_shortcuts";
const SET_SHORTCUT: &str = "plugin:qordia|set_shortcut";

/// The setting of the desk's mode among those `listed`.
fn theme_mode(listed: &Value) -> &Value {
    let mut listed = listed.as_array().unwrap().iter();
    let found = listed.find(|setting| setting["id"] == "qordia.desk.themeMode");
    found.unwrap()
}

#[test]
fn only_a_page_with_settings_manage_sees_or_changes_the_desks_settings() {
    let desk = desk();
    let news = label(&desk, "news");
    let calls = [LIST_SETTINGS, SET_ANY, LIST_SHORTCUTS, SET_SHORTCUT];
    let cases = calls.map(|call| ("an app without the permission", news.as_str(), NEWS, call));
    assert_denied(&desk, &cases);
    let dock = dock_label(&desk);
    let refused = invoke(&desk, &dock, module_page(), LIST_SETTINGS, json!({})).unwrap_err();
    let needs = "module `acme.dock` needs the `settings.manage` permission";
    assert!(refused.contains(needs), "{refused}");

    let chart = label(&desk, "chart");
    let listed = invoke(&desk, &chart, CHART, LIST_SETTINGS, json!({})).unwrap();
    assert_eq!(theme_mode(&listed)["from"], "default");
    let dark = json!({ "setting": "qordia.desk.themeMode", "value": "dark" });
    assert_eq!(invoke(&desk, &chart, CHART, SET_ANY, dark), Ok(Value::Null));
    let listed = invoke(&desk, &chart, CHART, LIST_SETTINGS, json!({})).unwrap();
    assert_eq!(
        (&theme_mode(&listed)["value"], &theme_mode(&listed)["from"]),
        (&json!("dark"), &json!("user"))
    );
    let shortcuts = invoke(&desk, &chart, CHART, LIST_SHORTCUTS, json!({}));
    assert_eq!(
        shortcuts,
        Ok(json!([])),
        "the desk's modules have no commands"
    );
}

#[test]
fn a_setting_policy_locks_shows_as_locked_and_stays_as_it_is() {
    let mode = Lock::parse("qordia.desk.themeMode").unwrap();
    let desk = desk_locking(Locks::new(vec![mode]));
    let chart = label(&desk, "chart");
    let listed = invoke(&desk, &chart, CHART, LIST_SETTINGS, json!({})).unwrap();
    assert_eq!(theme_mode(&listed)["locked"], true);
    let back = json!({ "setting": "qordia.desk.themeMode", "value": null });
    let refused = invoke(&desk, &chart, CHART, SET_ANY, back).unwrap_err();
    let refused: Value = serde_json::from_str(&refused).unwrap();
    assert_eq!(refused["code"], "permission_denied");
    assert_eq!(refused["details"], json!({ "lockedBy": "policy" }));
}
