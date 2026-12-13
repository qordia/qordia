//! `LockedSettings`: the settings users may not change.

use qordia_core::Limit;
use serde_json::json;

use crate::support::{levels, machine};

#[test]
fn nothing_is_locked_unless_policy_says() {
    let locks = levels(None, None).locked_settings();
    assert!(!locks.locks("qordia.desk.themeMode"));
    let empty = machine(json!({ "LockedSettings": [] }));
    assert!(!empty.locked_settings().locks("qordia.desk.themeMode"));
    assert!(empty.issues().is_empty(), "{:?}", empty.issues());
}

#[test]
fn what_either_level_locks_is_locked() {
    let policies = levels(
        Some(json!({ "LockedSettings": ["qordia.desk.themeMode"] })),
        // Pasted with a space, as the Group Policy editor's list box allows.
        Some(json!({ "LockedSettings": [" qordia.dock.* "] })),
    );
    let locks = policies.locked_settings();
    assert!(locks.locks("qordia.desk.themeMode"));
    assert!(locks.locks("qordia.dock.position"));
    assert!(!locks.locks("qordia.desk.locale"));
    assert!(policies.issues().is_empty(), "{:?}", policies.issues());
}

#[test]
fn a_lock_list_that_cannot_be_read_locks_every_setting() {
    let too_many = vec!["acme.dock.x"; Limit::PolicyEntries.max() + 1];
    let cases = [
        (
            json!("qordia.desk.themeMode"),
            "machine policy: LockedSettings",
        ),
        (json!(too_many), "machine policy: LockedSettings"),
        (
            json!(["qordia.dock.*", 7]),
            "machine policy: LockedSettings[1]",
        ),
        (
            json!(["qordia.dock.*", "dock"]),
            "machine policy: LockedSettings[1]",
        ),
    ];
    for (list, path) in cases {
        let policies = machine(json!({ "LockedSettings": list }));
        assert!(
            policies.locked_settings().locks("acme.anything.at.all"),
            "{list}"
        );
        let issues = policies.issues();
        assert_eq!(issues.len(), 1, "{list}: {issues:?}");
        assert_eq!(issues[0].path, path);
        assert!(
            issues[0].problem.contains("every setting is locked"),
            "{}",
            issues[0].problem
        );
    }
}
