//! A desk that runs headless: programs on its bridge and its extensions run, and it opens no
//! window, screen or layout, so the layout its user saved stays as it was.

use std::sync::Arc;

use qordia_core::Classify;
use qordia_permissions::Command;
use qordia_runtime::{Caller, RuntimeError, TICK, check_headless_modules};
use qordia_types::ErrorCode;
use serde_json::{Value, json};

use crate::bridge::joined;
use crate::choosing::{desk_with_modules, heard, registry_of, resolver};
use crate::intercepting::interceptor;
use crate::layouts::{SAVED, apps};
use crate::loading::fixture_manifest;
use crate::supervising::{PRICER, with_pricer};
use crate::support::{Desk, app, desk_for, fixture_with, push_prices};

/// `desk`, started headless.
fn headless(mut desk: Desk) -> Desk {
    desk.runtime = desk.runtime.with_headless(true);
    desk.runtime.start();
    desk
}

#[test]
fn a_headless_desk_opens_nothing_and_leaves_the_users_layout_as_it_was() {
    let windowed = desk_for(fixture_with(push_prices), Arc::default());
    windowed.runtime.start();
    windowed.serve();
    windowed.open("ladder");
    let autosave = windowed.runtime.manifest().state().autosave;
    windowed.wait(autosave);
    windowed.wait(SAVED);

    let desk = headless(desk_for(fixture_with(push_prices), windowed.store.clone()));
    desk.wait(autosave);
    desk.wait(SAVED);
    let after = desk.again().serve();
    assert_eq!(apps(&after), ["blotter", "chart", "ladder"]);
    assert_eq!(desk.serve(), []);
    assert_eq!(desk.host.splashes(), [false; 0]);
    assert_eq!(desk.hotkeys.take(), Vec::<Vec<String>>::new());
}

#[test]
fn a_headless_desk_refuses_at_once_to_open_a_window() {
    let desk = headless(desk_for(fixture_with(push_prices), Arc::default()));
    let refused = desk.runtime.launch_app(&app("blotter")).unwrap_err();
    assert_eq!(refused, RuntimeError::Headless);
    assert_eq!(refused.code(), ErrorCode::Unavailable);

    let program = desk.runtime.bridge_join(&app("prices"), |_| {}).unwrap().0;
    desk.post(
        &program,
        "openRequest",
        &json!({ "app": { "appId": "blotter" } }),
    );
    let sent = desk.bridge.sent.take();
    let response = sent.iter().find(|(_, m)| m["type"] == "openResponse");
    let response = &response.unwrap().1;
    assert_eq!(response["payload"]["error"], "AppNotFound", "{sent:?}");
    assert_eq!(desk.serve(), []);
}

#[test]
fn the_extensions_of_a_headless_desk_start() {
    let (desk, _folder) = with_pricer(fixture_with(push_prices));
    let desk = headless(desk);
    desk.processes.open();
    desk.wait(TICK);
    assert_eq!(desk.processes.started(), [(PRICER.to_owned(), 1001)]);
}

#[test]
fn a_headless_desk_cancels_a_choice_at_once_as_it_opens_no_resolver() {
    let manifest = fixture_with(push_prices);
    let desk = headless(desk_with_modules(manifest, &[resolver("acme.resolver")]));
    let programs: Vec<_> = (0..2).map(|_| joined(&desk)).collect();
    let apps = programs
        .iter()
        .map(|p| json!({ "appId": "prices", "instanceId": p.as_str() }));
    let options = json!([{ "intent": { "name": "GetPrice" }, "apps": apps.collect::<Vec<_>>() }]);
    let args = json!({ "appIntents": options });
    let first = Caller::Bridge(programs[0].clone());
    let raised = desk.call_as(&first, Command::Fdc3ChooseIntent, &args);
    assert!(raised.ok().is_null());
    assert_eq!(heard(&desk), []);
}

#[test]
fn a_desk_whose_modules_intercept_broadcasts_does_not_run_headless() {
    let manifest = fixture_manifest();
    let resolving = registry_of(&manifest, &[resolver("acme.resolver")]);
    assert_eq!(check_headless_modules(&resolving), Ok(()));
    let guarded = registry_of(&manifest, &[interceptor("acme.guard", 100)]);
    let refused = check_headless_modules(&guarded).unwrap_err().to_string();
    assert!(refused.ends_with("its modules intercept broadcasts, which they do only in a window"));
}

#[test]
fn on_a_headless_desk_an_intent_goes_to_the_app_that_runs_and_not_to_one_with_windows() {
    let desk = headless(desk_for(fixture_with(push_prices), Arc::default()));
    let [charting, raising] = [joined(&desk), joined(&desk)];
    let listen = json!({ "intent": "ViewChart" });
    desk.post(&charting, "addIntentListenerRequest", &listen);
    desk.bridge.sent.take();
    let context = json!({ "type": "fdc3.instrument", "id": { "ticker": "AAPL" } });
    let raise = json!({ "intent": "ViewChart", "context": context });
    desk.post(&raising, "raiseIntentRequest", &raise);
    let sent = desk.bridge.sent.take();
    let to_charting = |(to, message): &(String, Value)| {
        to == charting.as_str() && message["type"] == "intentEvent"
    };
    assert!(sent.iter().any(to_charting), "{sent:?}");
}
