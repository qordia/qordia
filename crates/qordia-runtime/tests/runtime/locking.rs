//! Settings machine policy locks: the desk's value applies, and the user may not change them.

use std::sync::Arc;

use qordia_core::InstanceId;
use qordia_modules::{Lock, Locks};
use qordia_types::ErrorCode;
use qordia_types::audit_event_v1::AuditType;
use qordia_workspace::fakes::MemoryStore;
use serde_json::{Value, json};

use crate::choosing::{heard_by, listed_of, registry_from, start, window};
use crate::settings::{changed, get, set, toasts};
use crate::support::{Answered, Desk, desk_with};
use crate::theming::{manifest_with, pick, theme};

/// What policy locks of `locked`.
pub(crate) fn locks(locked: &[&str]) -> Locks {
    Locks::new(locked.iter().map(|raw| Lock::parse(raw).unwrap()).collect())
}

/// The fixture desk, dark, with the module `acme.toasts`, whose `seconds` the desk sets to 9, then
/// the modules `others`, its state in `store`, and what policy locks of `locked`: started, with
/// its windows.
pub(crate) fn desk_with_toasts(
    locked: &[&str],
    store: Arc<MemoryStore>,
    others: &[Value],
) -> (Desk, Vec<(String, InstanceId)>) {
    let manifest = manifest_with(&json!({ "mode": "dark" }));
    let mut toasts = listed_of(&toasts());
    toasts.entry.settings.insert("seconds".to_owned(), json!(9));
    let mut listed = vec![toasts];
    listed.extend(others.iter().map(listed_of));
    let mut registry = registry_from(&manifest, listed);
    registry.set_locks(locks(locked));
    start(desk_with(manifest, registry, store, None))
}

fn desk(locked: &[&str], store: Arc<MemoryStore>) -> (Desk, Vec<(String, InstanceId)>) {
    desk_with_toasts(locked, store, &[])
}

/// That the call was refused as one policy locks.
pub(crate) fn refused_by_policy(answer: &Answered, setting: &str) {
    let refusal = answer.refusal();
    assert_eq!(refusal.code, ErrorCode::PermissionDenied);
    assert_eq!(
        refusal.message,
        format!("machine policy locks `{setting}`, so it cannot be changed")
    );
    assert_eq!(refusal.details["lockedBy"], "policy");
}

#[test]
fn a_locked_setting_keeps_the_desks_value_and_the_user_cannot_change_it() {
    let (desk, opened) = desk(&["acme.toasts.*"], Arc::default());
    let toasts = window(&opened, "acme.toasts");
    assert_eq!(get(&desk, &toasts, "seconds").ok(), 9);
    for value in [json!(9), json!(4), Value::Null] {
        let answer = set(&desk, &toasts, "seconds", &value);
        refused_by_policy(&answer, "acme.toasts.seconds");
    }
    assert_eq!(get(&desk, &toasts, "seconds").ok(), 9);
    assert!(heard_by(&desk, &toasts).is_empty(), "nothing changed");
    let records = desk.audited.records();
    let record = records.last().unwrap();
    assert_eq!(record.type_, AuditType::PermissionDenied);
    assert_eq!(record.permission.as_ref().unwrap().needs, None);
}

#[test]
fn a_users_value_from_before_the_lock_is_kept_but_unused() {
    let store = Arc::new(MemoryStore::new());
    let (free, opened) = desk(&[], store.clone());
    let toasts = window(&opened, "acme.toasts");
    set(&free, &toasts, "seconds", &json!(3)).ok();
    assert_eq!(heard_by(&free, &toasts), [changed(3)]);

    let (locked, opened) = desk(&["acme.toasts.seconds"], store.clone());
    let seconds = get(&locked, &window(&opened, "acme.toasts"), "seconds");
    assert_eq!(seconds.ok(), 9);
    let (unlocked, opened) = desk(&["acme.toasts.place"], store);
    let seconds = get(&unlocked, &window(&opened, "acme.toasts"), "seconds");
    assert_eq!(seconds.ok(), 3);
}

#[test]
fn a_locked_mode_is_the_desks_and_the_user_cannot_pick_another() {
    let (locked, opened) = desk(&["qordia.desk.themeMode"], Arc::default());
    let blotter = window(&opened, "blotter");
    let state = theme(&locked, &blotter);
    assert_eq!(state["mode"], "dark");
    assert_eq!(state["locked"], true);
    refused_by_policy(&pick(&locked, &blotter, "light"), "qordia.desk.themeMode");

    let (free, opened) = desk(&["qordia.dock.*"], Arc::default());
    assert_eq!(theme(&free, &window(&opened, "blotter"))["locked"], false);
}
