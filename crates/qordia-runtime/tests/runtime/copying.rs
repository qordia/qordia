//! Copies that stay in the desk: which windows give it one, and which get it back.

use qordia_core::InstanceId;
use qordia_manifest::Manifest;
use qordia_permissions::Command;
use qordia_types::ErrorCode;
use qordia_types::manifest_v1::ClipboardReach;
use qordia_windows::Protection;
use serde_json::{Value, json};

use crate::choosing::{by_app, desk_with_modules, start, window};
use crate::commands::audit;
use crate::edges::show;
use crate::hotkeys::focus;
use crate::layouts::opened;
use crate::support::{Answered, Desk, fixture_with, manifest_with_sign_in, sign_in, signed_in_on};

/// The fixture's desk, where the copies of the blotter go as far as `reach`.
fn reaching(reach: &str) -> Manifest {
    fixture_with(|manifest| {
        manifest["apps"][0]["protection"] = json!({ "clipboard": reach });
    })
}

/// That desk, started, with the window of each app and of a module.
fn desk_where_copies_reach(reach: &str) -> (Desk, Vec<(String, InstanceId)>) {
    start(desk_with_modules(reaching(reach), &[audit()]))
}

/// Policy that keeps every copy in the desk.
fn in_desk() -> Protection {
    Protection {
        clipboard: ClipboardReach::Desk,
        ..Protection::default()
    }
}

/// The user copies `copy` in the window `me`, which they go to first.
fn copies(desk: &Desk, me: &InstanceId, copy: &Value) -> Answered {
    focus(desk, me, true);
    desk.call(me, Command::KeepCopy, &json!({ "copy": copy }))
}

/// What the user pastes in the window `me`, which they go to first.
fn pasted(desk: &Desk, me: &InstanceId) -> Value {
    focus(desk, me, true);
    desk.call(me, Command::KeptCopy, &json!({})).ok()
}

#[test]
fn a_copy_that_stays_in_the_desk_goes_to_the_window_the_user_pastes_it_in() {
    let (desk, windows) = desk_where_copies_reach("desk");
    let (blotter, chart) = (window(&windows, "blotter"), window(&windows, "chart"));
    assert_eq!(pasted(&desk, &chart), Value::Null);
    let copy = json!({ "text/plain": "ACME 42", "text/html": "<b>ACME</b> 42" });
    assert_eq!(copies(&desk, &blotter, &copy).ok(), Value::Null);
    // The chart does not have the keyboard yet, so it cannot read what the user copies elsewhere.
    let behind = desk.call(&chart, Command::KeptCopy, &json!({}));
    assert_eq!(behind.ok(), Value::Null);
    assert_eq!(pasted(&desk, &chart), copy);
    assert_eq!(pasted(&desk, &blotter), copy);
    let audit = window(&windows, "acme.audit");
    show(&desk, &audit, true);
    focus(&desk, &audit, true);
    let module = desk.call_module(&audit, Command::KeptCopy, &json!({}));
    assert_eq!(module.ok(), copy);
}

#[test]
fn a_copy_that_stays_in_its_app_goes_to_no_other() {
    let (desk, windows) = desk_where_copies_reach("app");
    let (blotter, chart) = (window(&windows, "blotter"), window(&windows, "chart"));
    let copy = json!({ "text/plain": "ACME 42" });
    copies(&desk, &blotter, &copy).ok();
    assert_eq!(pasted(&desk, &chart), Value::Null);
    let second = desk.open("blotter");
    assert_eq!(pasted(&desk, &second), copy);
}

#[test]
fn a_window_whose_copies_go_anywhere_gives_the_desk_none() {
    let (desk, windows) = desk_where_copies_reach("desk");
    let (blotter, chart) = (window(&windows, "blotter"), window(&windows, "chart"));
    let copy = json!({ "text/plain": "ACME 42" });
    copies(&desk, &blotter, &copy).ok();
    let planted = copies(&desk, &chart, &json!({ "text/plain": "planted" }));
    assert_eq!(planted.error().0, ErrorCode::InvalidInput);
    assert_eq!(pasted(&desk, &chart), copy);
}

#[test]
fn a_copy_that_cannot_be_kept_leaves_no_older_one_to_paste() {
    let (desk, windows) = desk_where_copies_reach("desk");
    let (blotter, chart) = (window(&windows, "blotter"), window(&windows, "chart"));
    let copy = json!({ "text/plain": "ACME 42" });
    let huge = "x".repeat(4 * 1024 * 1024);
    let html = json!({ "text/plain": "ACME 42", "text/html": huge });
    copies(&desk, &blotter, &html).ok();
    assert_eq!(pasted(&desk, &blotter), copy, "its text fits");
    let large = json!({ "text/plain": huge });
    for large in [large, json!({ "text/html": huge })] {
        copies(&desk, &blotter, &copy).ok();
        let refused = copies(&desk, &blotter, &large);
        assert_eq!(refused.error().0, ErrorCode::LimitExceeded);
        assert_eq!(pasted(&desk, &blotter), Value::Null);
    }
    // From a window without the keyboard.
    copies(&desk, &blotter, &copy).ok();
    focus(&desk, &chart, true);
    let behind = desk.call(&blotter, Command::KeepCopy, &json!({ "copy": copy }));
    assert_eq!(behind.error().0, ErrorCode::InvalidInput);
    assert_eq!(pasted(&desk, &blotter), Value::Null);
}

#[test]
fn a_copy_is_gone_once_its_user_signs_out() {
    let mut manifest = manifest_with_sign_in();
    manifest.protect(in_desk());
    let desk = desk_with_modules(manifest, &[]);
    let windows = by_app(signed_in_on(&desk));
    let blotter = window(&windows, "blotter");
    let copy = json!({ "text/plain": "ACME 42" });
    copies(&desk, &blotter, &copy).ok();
    desk.idle();
    let locked = desk.call(&blotter, Command::KeptCopy, &json!({}));
    assert_eq!(locked.error().0, ErrorCode::Unauthenticated);
    desk.come_back();
    assert_eq!(pasted(&desk, &blotter), copy);
    desk.runtime.sign_out();
    desk.serve();
    desk.user.set("bob");
    sign_in(&desk);
    desk.serve();
    assert_eq!(pasted(&desk, &desk.open("blotter")), Value::Null);
}

#[test]
fn every_window_where_a_copy_that_stays_may_be_pasted_knows_its_notice() {
    let notices = |manifest: Manifest| {
        let desk = desk_with_modules(manifest, &[audit()]);
        desk.runtime.start();
        let requests = desk.host.take();
        let specs = opened(&requests).into_iter();
        specs
            .map(|spec| spec.copy_notice.clone())
            .collect::<Vec<_>>()
    };
    let notice = Some("What you copied in Test Desk cannot be pasted here.".to_owned());
    // The module's window, the blotter's and the chart's.
    assert_eq!(
        notices(reaching("desk")),
        [notice.clone(), notice.clone(), notice.clone()]
    );
    assert_eq!(notices(reaching("app")), [None, notice, None]);
    for reach in ["allow", "block"] {
        assert_eq!(notices(reaching(reach)), [None, None, None], "{reach}");
    }

    // Where no app's copies stay, but policy keeps those of modules.
    let mut manifest = fixture_with(|manifest| {
        for app in manifest["apps"].as_array_mut().unwrap() {
            app["protection"] = json!({ "clipboard": "block" });
        }
    });
    manifest.protect(in_desk());
    assert!(notices(manifest).iter().all(Option::is_some));
}
