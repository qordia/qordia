//! State that apps and modules keep: who may use which, and who hears that it changed.

use core::time::Duration;

use qordia_core::InstanceId;
use qordia_permissions::Command;
use qordia_types::ErrorCode;
use serde_json::{Value, json};

use crate::modules::{module_window, signed_in_with};
use crate::slots::{brand, signed_out_shown};
use crate::support::{Desk, desk, manifest_signing_in, sign_in, signed_in};

#[test]
fn an_app_keeps_state_of_its_own() {
    let desk = desk();
    let (chart, other) = (desk.open("chart"), desk.open("chart"));
    let blotter = desk.open("blotter");
    let key = json!({ "key": "zoom" });
    assert_eq!(desk.call(&chart, Command::GetState, &key).ok(), Value::Null);
    desk.events.take();
    let set = json!({ "key": "zoom", "value": { "level": 2 } });
    desk.call(&chart, Command::SetState, &set).ok();
    let event = json!({
        "type": "state.changed", "scope": "app", "key": "zoom", "value": { "level": 2 },
    });
    let mut hearing = vec![chart.clone(), other.clone()];
    hearing.sort();
    assert_eq!(desk.events.take(), [(event, hearing.clone())]);
    let zoom = |instance| desk.call(instance, Command::GetState, &key).ok();
    assert_eq!(zoom(&other), json!({ "level": 2 }));
    assert_eq!(zoom(&blotter), Value::Null);
    desk.call(&other, Command::DeleteState, &key).ok();
    assert_eq!(zoom(&chart), Value::Null);
    let event = json!({ "type": "state.changed", "scope": "app", "key": "zoom" });
    assert_eq!(desk.events.take(), [(event, hearing)]);
}

#[test]
fn apps_share_state_with_permission() {
    let desk = desk();
    let (blotter, chart) = (desk.open("blotter"), desk.open("chart"));
    let dock = desk.open("dock");
    desk.events.take();
    for scope in ["user", "machine"] {
        let set = json!({ "scope": scope, "key": "theme", "value": "dark" });
        desk.call(&chart, Command::SetState, &set).ok();
        let (_, hearing) = desk.events.take().remove(0);
        assert!(hearing.contains(&chart) && hearing.contains(&dock));
        assert!(!hearing.contains(&blotter));
        let theme = |from| desk.call(from, Command::GetState, &set);
        assert_eq!(theme(&dock).ok(), "dark");
        assert_eq!(theme(&blotter).error().0, ErrorCode::PermissionDenied);
    }
    let set = json!({ "scope": "team", "key": "theme", "value": "dark" });
    let denied = desk.call(&chart, Command::SetState, &set).error();
    assert_eq!(denied.0, ErrorCode::PermissionDenied);
    assert_eq!(desk.event_types(), [] as [Value; 0]);
}

#[test]
fn an_app_saves_its_work_before_it_closes() {
    let desk = signed_in();
    let chart = desk.open("chart");
    desk.runtime.sign_out();
    let draft = json!({ "key": "draft", "value": "buy" });
    desk.call(&chart, Command::SetState, &draft).ok();
    // Someone else signs in before the window has closed.
    desk.user.set("bob");
    sign_in(&desk);
    let late = json!({ "key": "draft", "value": "sell" });
    desk.call(&chart, Command::SetState, &late).ok();
    let read = |from| desk.call(from, Command::GetState, &draft).ok();
    assert_eq!(read(&chart), "sell");
    desk.wait(Duration::from_secs(5));
    assert_eq!(read(&desk.open("chart")), Value::Null);
}

/// A desk where alice has signed in, with the module `acme.audit` and the app `acme-audit`, whose
/// keys are the same.
fn with_module() -> (Desk, InstanceId) {
    signed_in_with(manifest_signing_in(|manifest| {
        let twin = json!({ "appId": "acme-audit", "title": "Twin", "type": "web",
            "details": { "url": "https://twin.example/" } });
        manifest["apps"].as_array_mut().unwrap().push(twin);
    }))
}

#[test]
fn a_module_keeps_state_that_no_app_reaches() {
    let (desk, audit) = with_module();
    let twin = desk.open("acme-audit");
    desk.events.take();
    let set = json!({ "key": "seen", "value": 3 });
    desk.call_module(&audit, Command::SetState, &set).ok();
    let event = json!({ "type": "state.changed", "scope": "app", "key": "seen", "value": 3 });
    assert_eq!(desk.events.take(), [(event, vec![audit.clone()])]);
    let key = json!({ "key": "seen" });
    assert_eq!(desk.call(&twin, Command::GetState, &key).ok(), Value::Null);
    desk.call(&twin, Command::DeleteState, &key).ok();
    let seen = desk.call_module(&audit, Command::GetState, &key);
    assert_eq!(seen.ok(), 3);
    let shared = json!({ "key": "seen", "scope": "user" });
    let refused = desk.call_module(&audit, Command::GetState, &shared).error();
    assert_eq!(refused.0, ErrorCode::PermissionDenied);
}

#[test]
fn a_modules_window_keeps_state_for_the_user_it_opened_for() {
    let (desk, audit) = with_module();
    desk.runtime.sign_out();
    let set = |from, seen: u8| {
        let set = json!({ "key": "seen", "value": seen });
        desk.call_module(from, Command::SetState, &set).ok();
    };
    set(&audit, 3);
    // Someone else signs in before the window has closed.
    desk.user.set("bob");
    sign_in(&desk);
    let theirs = module_window(&desk).instance;
    desk.opened(&theirs);
    desk.events.take();
    set(&audit, 4);
    assert_eq!(desk.events.take()[0].1, [], "nobody else hears of it");
    let seen = |from| {
        let key = json!({ "key": "seen" });
        desk.call_module(from, Command::GetState, &key).ok()
    };
    assert_eq!((seen(&audit), seen(&theirs)), (json!(4), Value::Null));
}

#[test]
fn a_module_has_no_state_in_a_slot_that_shows_with_nobody_signed_in() {
    let (desk, brand) = signed_out_shown(&[brand()]);
    let read = || {
        let key = json!({ "key": "seen" });
        desk.call_module(&brand, Command::GetState, &key).error().0
    };
    assert_eq!(read(), ErrorCode::Unauthenticated);
    sign_in(&desk);
    assert_eq!(read(), ErrorCode::Unauthenticated);
}

#[test]
fn a_module_hears_of_its_state_while_the_desk_is_locked() {
    let (desk, audit) = with_module();
    desk.idle();
    desk.events.take();
    let set = json!({ "key": "seen", "value": 3 });
    desk.call_module(&audit, Command::SetState, &set).ok();
    let (event, hearing) = desk.events.take().pop().unwrap();
    assert_eq!((&event["value"], hearing), (&json!(3), vec![audit]));
}
