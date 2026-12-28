//! Apps and modules for some roles: for anyone else the desk is as if it did not list them.

use core::time::Duration;
use std::collections::BTreeSet;
use std::iter;
use std::sync::Arc;

use qordia_core::InstanceId;
use qordia_permissions::Command;
use qordia_types::ErrorCode;
use qordia_windows::fakes::Request;
use serde_json::{Value, json};

use crate::choosing::{self, by_app, listed_of, registry_from, window};
use crate::commands::{self, tools};
use crate::intercepting::{self, interceptor};
use crate::layouts;
use crate::support::{
    Desk, app, desk_with, fixture_with, respond, sign_in_page, sign_in_settings, sign_out,
    signed_in_on,
};

/// A computer that slept this long has its session refreshed as it wakes.
const ASLEEP: Duration = Duration::from_mins(1);

const NOTHING: [&str; 0] = [];

/// A module anyone has, which may launch apps and answers intent choices.
fn home() -> Value {
    json!({"id": "acme.home", "version": "1.0.0", "engine": "*", "title": "Home",
        "main": "index.js", "permissions": ["apps.launch", "intents.resolve"]})
}

/// A desk whose charts, tools and `more` modules are for traders, where nobody has signed in.
fn desk(more: &[Value]) -> Desk {
    let manifest = fixture_with(|manifest| {
        manifest["auth"] = sign_in_settings();
        manifest["auth"]["roles"] = json!({ "grants": { "trader": ["g1"], "risk": ["g2"] } });
        manifest["apps"][0]["categories"] = json!(["orders"]);
        manifest["apps"][1]["categories"] = json!(["charts"]);
        manifest["apps"][1]["roles"] = json!(["trader"]);
        manifest["apps"][2]["roles"] = json!(["risk", "trader"]);
    });
    let tools = tools();
    let for_traders = iter::once(&tools).chain(more).map(|module| {
        let mut listed = listed_of(module);
        listed.entry.roles = BTreeSet::from(["trader".to_owned()]);
        listed
    });
    let modules = iter::once(listed_of(&home())).chain(for_traders).collect();
    let registry = registry_from(&manifest, modules);
    desk_with(manifest, registry, Arc::default(), None)
}

/// [`desk`], where a user in `groups` has signed in, and the windows that opened.
fn signed_in(groups: &[&str]) -> (Desk, Vec<(String, InstanceId)>) {
    signed_in_with(groups, &[])
}

fn signed_in_with(groups: &[&str], more: &[Value]) -> (Desk, Vec<(String, InstanceId)>) {
    let desk = desk(more);
    desk.idp.set_claim("groups", json!(groups));
    let opened = by_app(signed_in_on(&desk));
    (desk, opened)
}

fn names(opened: &[(String, InstanceId)]) -> Vec<&str> {
    opened.iter().map(|(app, _)| app.as_str()).collect()
}

/// The apps `home` may launch.
fn apps(desk: &Desk, home: &InstanceId) -> Vec<String> {
    let listed = desk.call_module(home, Command::ListApps, &json!({})).ok();
    let listed = listed.as_array().unwrap().iter();
    let ids = listed.map(|app| app["appId"].as_str().unwrap().to_owned());
    ids.collect()
}

/// The titles of the categories of the apps `home` may launch.
fn categories(desk: &Desk, home: &InstanceId) -> Vec<String> {
    let listed = desk.call_module(home, Command::ListCategories, &json!({}));
    let listed = listed.ok();
    let listed = listed.as_array().unwrap().iter();
    let titles = listed.map(|it| it["title"].as_str().unwrap().to_owned());
    titles.collect()
}

/// The commands of the tray menu.
fn tray(desk: &Desk) -> Vec<String> {
    let commands = desk.host.text().unwrap().commands.into_iter();
    commands.map(|command| command.id).collect()
}

/// The provider answers the session's next refresh for a user now in `groups`. Returns what the
/// desk asked of the host.
pub(crate) fn moved_to(desk: &Desk, groups: &[&str]) -> Vec<Request> {
    desk.serve();
    desk.idp.set_claim("groups", json!(groups));
    desk.wait(ASLEEP);
    respond(desk);
    desk.serve()
}

#[test]
fn someone_without_the_role_has_neither_the_app_nor_the_module() {
    let (desk, windows) = signed_in(&["elsewhere"]);
    assert_eq!(names(&windows), ["acme.home", "blotter"], "not the chart");
    let home = window(&windows, "acme.home");
    assert_eq!(apps(&desk, &home), ["blotter", "dock"]);
    assert_eq!(categories(&desk, &home), ["Orders"], "not the charts");
    assert_eq!(tray(&desk), NOTHING);

    let launch = |id: &str| {
        let args = json!({ "appId": id });
        desk.call_module(&home, Command::LaunchApp, &args).error()
    };
    let (code, chart) = launch("chart");
    let nothing = (code, chart.replace("chart", "nothing"));
    assert_eq!(launch("nothing"), nothing, "a refusal tells no more");
    assert_eq!(code, ErrorCode::NotFound);

    let list = desk.call_module(&home, Command::ListCommands, &json!({}));
    assert_eq!(list.ok(), json!([]));
    let run = commands::run(&desk, &home, "acme.tools.show");
    assert_eq!(run.error().0, ErrorCode::NotFound);

    let blotter = window(&windows, "blotter");
    desk.runtime.fdc3_connect(&blotter, || {}).unwrap();
    let intent = json!({ "intent": "ViewChart" });
    let found = layouts::ask(&desk, &blotter, "findIntentRequest", &intent);
    assert_eq!(found["error"], "NoAppsFound");
}

#[test]
fn one_of_the_roles_is_enough() {
    let (desk, windows) = signed_in(&["g1"]);
    assert_eq!(
        names(&windows),
        ["acme.home", "acme.tools", "blotter", "chart"]
    );
    let home = window(&windows, "acme.home");
    assert_eq!(apps(&desk, &home), ["blotter", "chart", "ladder", "dock"]);
    assert_eq!(tray(&desk), ["acme.tools.show"]);

    let (desk, windows) = signed_in(&["g2"]);
    let home = window(&windows, "acme.home");
    assert_eq!(apps(&desk, &home), ["blotter", "ladder", "dock"]);

    let (desk, _) = signed_in(&["g1"]);
    sign_out(&desk);
    assert_eq!(tray(&desk), NOTHING, "nobody has a role");
}

#[test]
fn a_user_who_loses_a_role_loses_its_windows_and_one_who_gains_it_gets_its_modules() {
    let (desk, windows) = signed_in(&["g1"]);
    let requests = moved_to(&desk, &[]);
    let closed = |id: &str| requests.contains(&Request::Close(window(&windows, id)));
    assert!(closed("chart") && closed("acme.tools") && !closed("blotter"));
    // The modules start again, with what the user has now.
    assert_eq!(layouts::apps(&requests), ["acme.home"]);
    assert_eq!(tray(&desk), NOTHING);
    assert!(desk.runtime.launch_app(&app("chart")).is_err());

    let again = moved_to(&desk, &["g1"]);
    assert_eq!(layouts::apps(&again), ["acme.home", "acme.tools"]);
    assert_eq!(tray(&desk), ["acme.tools.show"]);
    desk.runtime.launch_app(&app("chart")).unwrap();

    // Another role, which brings nothing that a trader does not have.
    assert_eq!(moved_to(&desk, &["g1", "g2"]), []);
}

#[test]
fn a_locked_desk_keeps_its_windows_until_someone_without_the_role_comes_back() {
    let (desk, windows) = signed_in(&["g1"]);
    desk.idle();
    let locked = desk.serve();
    let chart = Request::Close(window(&windows, "chart"));
    assert!(!locked.contains(&chart), "{locked:?}");
    desk.idp.set_claim("groups", json!([]));
    desk.come_back();
    let back = desk.serve();
    let at = |wanted: &Request| back.iter().position(|request| request == wanted);
    let (closed, shown) = (at(&chart), at(&Request::ShowApps(true)));
    assert!(closed.is_some() && closed < shown, "{back:?}");
}

#[test]
fn a_window_that_opens_after_its_user_lost_the_role_closes() {
    let (desk, _) = signed_in(&["g1"]);
    let chart = desk.runtime.launch_app(&app("chart")).unwrap();
    desk.idp.set_claim("groups", json!([]));
    desk.wait(ASLEEP);
    respond(&desk);
    desk.host.take();
    desk.opened(&chart);
    assert!(desk.host.take().contains(&Request::Close(chart)));
}

#[test]
fn a_page_cannot_offer_the_user_an_app_they_may_not_have() {
    let (desk, windows) = signed_in(&["g2"]);
    let home = window(&windows, "acme.home");
    choosing::listen(&desk, &home, true).ok();
    choosing::raise(&desk, &window(&windows, "blotter"));
    let asked = choosing::heard_by(&desk, &home);
    let choices = asked[0]["choices"].as_array().unwrap();
    assert_eq!(choices.len(), 1, "{choices:?}");
    assert_eq!(choices[0]["app"]["appId"], "ladder");
}

#[test]
fn a_role_lasts_until_the_windows_of_who_signed_out_have_closed() {
    let guard = interceptor("acme.guard", 100);
    let (desk, windows) = signed_in_with(&["g1"], &[guard]);
    let guard = window(&windows, "acme.guard");
    intercepting::listen(&desk, &guard, "acme.guard.broadcasts", true).ok();
    let blotter = window(&windows, "blotter");
    desk.runtime.fdc3_connect(&blotter, || {}).unwrap();
    sign_in_page(&desk, Command::SignOut);
    layouts::broadcast(&desk, &blotter, &layouts::instrument("IBM"));
    let asked = intercepting::questions(&desk);
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0].1, guard);
    desk.wait(Duration::from_secs(1));
    assert_eq!(tray(&desk), NOTHING);
}

#[test]
fn a_layout_opens_without_the_apps_its_user_may_not_have() {
    let (desk, _) = signed_in(&["g1"]);
    let dock = layouts::open(&desk, "dock");
    let saving = layouts::save(&desk, &dock, "morning");
    desk.wait(Duration::from_secs(1));
    saving.ok();
    moved_to(&desk, &[]);
    let restore = json!({ "name": "morning" });
    desk.call(&dock, Command::RestoreWorkspace, &restore).ok();
    assert_eq!(layouts::apps(&desk.serve()), ["blotter", "dock"]);
}
