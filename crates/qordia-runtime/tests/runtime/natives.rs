//! Native apps: what the desk starts for its user, what it tells of it and records, which one agent no
//! asks for opens, and how the ones that close with the desk do so.

use core::time::Duration;
use std::sync::Arc;

use qordia_core::{InstanceId, Limit};
use qordia_manifest::Manifest;
use qordia_permissions::Command;
use qordia_runtime::fakes::AskedNative;
use qordia_runtime::{Became, NotStarted, TICK};
use qordia_types::ErrorCode;
use qordia_types::audit_event_v1::{AuditRecord, AuditType};
use qordia_windows::fakes::Request;
use serde_json::{Value, json};

use crate::agent_tools::call;
use crate::support::{
    Answered, Desk, app, desk_for, fixture_with, manifest_signing_in, sign_in, sign_out,
    signed_in_on,
};
use crate::{agents, approvals};

pub(crate) const RISK: &str = r"C:\Tools\risk.exe";

/// Adds `risk`, of which one runs at a time, and `sheet`, which closes with the desk.
fn push_natives(manifest: &mut Value) {
    let native = |id: &str, path: &str, runs: Value| {
        json!({ "appId": id, "title": id.to_uppercase(), "type": "native",
            "details": { "path": path, "arguments": "--desk main" }, "native": runs })
    };
    let apps = [
        native("risk", RISK, json!({ "instances": "one" })),
        native(
            "sheet",
            r"C:\Tools\sheet.exe",
            json!({ "closeWithDesk": true }),
        ),
    ];
    manifest["apps"].as_array_mut().unwrap().extend(apps);
}

fn natives() -> Manifest {
    fixture_with(push_natives)
}

/// A desk with the native apps, and the chart, which may launch apps.
fn desk() -> (Desk, InstanceId) {
    let desk = desk_for(natives(), Arc::default());
    let chart = desk.open("chart");
    (desk, chart)
}

/// The same, where alice has signed in.
fn signed_in() -> (Desk, InstanceId) {
    signed_in_to(push_natives)
}

/// The same, with the apps that `push` adds.
pub(crate) fn signed_in_to(push: impl FnOnce(&mut Value)) -> (Desk, InstanceId) {
    let desk = desk_for(manifest_signing_in(push), Arc::default());
    signed_in_on(&desk);
    let chart = desk.open("chart");
    desk.processes.asked();
    desk.host.take();
    (desk, chart)
}

pub(crate) fn open(desk: &Desk, from: &InstanceId, id: &str) -> Answered {
    desk.call(from, Command::LaunchApp, &json!({ "appId": id }))
}

/// The one instance that the desk has just asked to start.
pub(crate) fn begun(desk: &Desk) -> InstanceId {
    let asked = desk.processes.asked();
    let [AskedNative::Begin(instance, _)] = &asked[..] else {
        panic!("{asked:?}")
    };
    instance.clone()
}

pub(crate) fn becomes(desk: &Desk, instance: &InstanceId, became: Became) {
    desk.processes.becomes(instance, became);
    desk.wait(TICK);
}

/// Opens `id` from `chart`, whose program starts.
pub(crate) fn started(desk: &Desk, chart: &InstanceId, id: &str) -> InstanceId {
    let opened = open(desk, chart, id);
    let instance = begun(desk);
    becomes(desk, &instance, Became::Started(RISK.to_owned()));
    assert_eq!(opened.ok()["instanceId"], instance.as_str());
    instance
}

/// The records of native apps.
pub(crate) fn records(desk: &Desk) -> Vec<AuditRecord> {
    let all = desk.audited.records().into_iter();
    all.filter(|record| record.program.is_some()).collect()
}

#[test]
fn a_native_app_answers_once_it_runs_and_is_recorded_without_its_arguments() {
    let (desk, chart) = desk();
    let opened = open(&desk, &chart, "risk");
    let asked = desk.processes.asked();
    let [AskedNative::Begin(instance, native)] = &asked[..] else {
        panic!("{asked:?}")
    };
    assert_eq!(native.arguments, ["--desk", "main"]);
    desk.wait(TICK);
    assert!(opened.is_waiting(), "it does not run yet");
    becomes(&desk, instance, Became::Started(RISK.to_owned()));
    let risk = json!({ "instanceId": instance.as_str(), "appId": "risk", "title": "RISK",
        "native": true });
    assert_eq!(opened.ok(), risk);
    becomes(&desk, instance, Became::Ended);

    let records = records(&desk);
    let kinds: Vec<AuditType> = records.iter().map(|record| record.type_).collect();
    assert_eq!(kinds, [AuditType::AppLaunched, AuditType::AppClosed]);
    for record in records {
        let text = serde_json::to_string(&record).unwrap();
        assert!(!text.contains("--desk"), "{text}");
        assert_eq!(record.program.unwrap().path.as_deref(), Some(RISK));
        let app = record.app.unwrap();
        assert_eq!(app.id, "risk");
        assert_eq!(app.instance.as_deref(), Some(instance.as_str()));
    }
}

#[test]
fn a_program_that_does_not_start_fails_the_call_and_the_app_is_listed_with_why() {
    let (desk, chart) = desk();
    let unavailable = || {
        let apps = desk.call(&chart, Command::ListApps, &json!({})).ok();
        let apps = apps.as_array().unwrap();
        let risk = apps.iter().find(|app| app["appId"] == "risk").unwrap();
        assert_eq!(risk["native"], true);
        risk.get("unavailable").cloned()
    };
    assert_eq!(unavailable(), None);
    let opened = open(&desk, &chart, "risk");
    let why = NotStarted {
        code: ErrorCode::PermissionDenied,
        reason: "policy lists no such program".to_owned(),
        path: RISK.to_owned(),
    };
    becomes(&desk, &begun(&desk), Became::Refused(why));
    let refused = "app `risk` did not start: policy lists no such program";
    let expected = (ErrorCode::PermissionDenied, refused.to_owned());
    assert_eq!(opened.error(), expected);
    assert_eq!(unavailable(), Some(json!("policy lists no such program")));
    let [record] = <[_; 1]>::try_from(records(&desk)).unwrap();
    assert_eq!(record.type_, AuditType::AppRejected);
    assert_eq!(record.code, Some(ErrorCode::PermissionDenied));
    assert_eq!(
        record.reason.as_deref(),
        Some("policy lists no such program")
    );

    started(&desk, &chart, "risk");
    assert_eq!(unavailable(), None, "it can start after all");
}

#[test]
fn the_desk_finds_out_at_its_start_which_programs_can_start() {
    let (desk, chart) = desk();
    desk.runtime.start();
    let checked = ["risk", "sheet"].map(|id| AskedNative::Check(app(id)));
    assert_eq!(desk.processes.asked(), checked);
    desk.processes
        .found(&app("risk"), Some("there is no program"));
    desk.processes.found(&app("sheet"), None);
    desk.wait(TICK);
    let apps = desk.call(&chart, Command::ListApps, &json!({})).ok();
    let apps = apps.as_array().unwrap().iter();
    let why: Vec<_> = apps.filter_map(|app| app.get("unavailable")).collect();
    assert_eq!(why, ["there is no program"]);
    assert_eq!(records(&desk), [], "nobody asked to start it");
}

#[test]
fn an_app_that_runs_one_at_a_time_comes_to_the_front_when_opened_again() {
    let (desk, chart) = desk();
    let first = open(&desk, &chart, "risk");
    let instance = begun(&desk);
    let second = open(&desk, &chart, "risk");
    assert_eq!(desk.processes.asked(), [], "it starts already");
    becomes(&desk, &instance, Became::Started(RISK.to_owned()));
    assert_eq!(first.ok(), second.ok());
    assert_eq!(open(&desk, &chart, "risk").ok(), first.ok());
    assert_eq!(
        desk.processes.asked(),
        [AskedNative::Front(instance.clone())]
    );
    // The desk has yet to hear of it.
    desk.processes.becomes(&instance, Became::Ended);
    assert_ne!(started(&desk, &chart, "risk"), instance);
    let sheet = started(&desk, &chart, "sheet");
    assert_ne!(started(&desk, &chart, "sheet"), sheet, "many of it run");
}

#[test]
fn a_call_that_no_native_app_can_do_is_refused() {
    let (desk, chart) = desk();
    for (key, value) in [
        ("route", json!("/orders")),
        ("position", json!({ "x": 5, "y": 5 })),
        ("size", json!({ "width": 300, "height": 300 })),
        (
            "snapTo",
            json!({ "instanceId": chart.as_str(), "edge": "left" }),
        ),
        ("tabWith", json!(chart.as_str())),
    ] {
        let args = json!({ "appId": "risk", key: value });
        let refused = desk.call(&chart, Command::LaunchApp, &args).refusal();
        assert_eq!(refused.code, ErrorCode::InvalidInput, "{key}: {refused:?}");
    }
    assert_eq!(desk.processes.asked(), []);

    let risk = started(&desk, &chart, "risk");
    let dock = desk.open("dock");
    let id = json!({ "instanceId": risk.as_str() });
    let refused = desk.call(&dock, Command::FocusWindow, &id).refusal();
    assert_eq!(refused.code, ErrorCode::Unavailable);
    let windows = desk.call(&dock, Command::ListWindows, &json!({})).ok();
    let mut windows = windows.as_array().unwrap().iter();
    assert!(windows.all(|window| window["instanceId"] != risk.as_str()));
}

#[test]
fn a_desk_runs_so_many_native_apps_at_a_time() {
    let (desk, chart) = desk();
    for _ in 0..Limit::NativeApps.max() {
        started(&desk, &chart, "sheet");
    }
    let refused = open(&desk, &chart, "sheet").refusal();
    assert_eq!(refused.code, ErrorCode::LimitExceeded);
    assert_eq!(desk.processes.asked(), []);
}

#[test]
fn a_call_waits_so_long_for_a_program_that_starts_later() {
    let (desk, chart) = desk();
    let opened = open(&desk, &chart, "risk");
    let instance = begun(&desk);
    desk.wait(Duration::from_mins(1));
    assert_eq!(opened.refusal().code, ErrorCode::Timeout);
    becomes(&desk, &instance, Became::Started(RISK.to_owned()));
    let again = open(&desk, &chart, "risk").ok();
    assert_eq!(
        again["instanceId"],
        instance.as_str(),
        "it runs all the same"
    );
}

#[test]
fn an_agent_opens_no_native_app_and_the_user_is_not_asked() {
    let desk = signed_in_to(|manifest| {
        push_natives(manifest);
        // The desk with agents has a web app of this id.
        let apps = manifest["apps"].as_array_mut().unwrap();
        apps.retain(|app| app["appId"] != "risk");
        approvals::push_doers(manifest);
    });
    let (desk, _) = desk;
    let agent = desk.joined("assistant");
    desk.processes.asked();
    let sheet = json!({ "appId": "sheet" });
    for refused in [
        open(&desk, &agent, "sheet"),
        call(&desk, &agent, "open_app", &sheet),
    ] {
        let refused = refused.refusal();
        assert_eq!(refused.code, ErrorCode::PermissionDenied);
        assert_eq!(refused.details["reason"], "notForAgents");
    }
    desk.post(&agent, "openRequest", &json!({ "app": sheet }));
    let answered = agents::sent_to(&desk, &agent);
    assert_eq!(answered, [json!({ "error": "ResolverUnavailable" })]);
    assert!(!approvals::is_asked(&desk));
    assert_eq!(desk.processes.asked(), []);

    let named = |apps: &Value| apps.to_string().contains("sheet");
    let apps = desk.call(&agent, Command::ListApps, &json!({})).ok();
    assert!(!named(&apps), "nor is it told of one: {apps}");
    let found = call(&desk, &agent, "find_apps", &json!({})).ok();
    assert!(!named(&found), "{found}");
}

#[test]
fn quitting_closes_only_what_closes_with_the_desk_and_waits_for_it() {
    let (desk, chart) = signed_in();
    let risk = started(&desk, &chart, "risk");
    let sheet = started(&desk, &chart, "sheet");
    desk.runtime.quit();
    desk.wait(TICK);
    desk.wait(TICK);
    let close = |anew| AskedNative::Close(sheet.clone(), anew);
    assert_eq!(desk.processes.asked(), [close(true), close(false)]);
    assert!(!desk.host.take().contains(&Request::Quit));

    desk.wait(Duration::from_secs(10));
    assert_eq!(desk.processes.asked(), [AskedNative::End(sheet.clone())]);
    becomes(&desk, &sheet, Became::Ended);
    desk.wait(TICK);
    assert!(desk.host.take().contains(&Request::Quit));
    let closed = records(&desk)
        .into_iter()
        .filter(|it| it.type_ == AuditType::AppClosed);
    let closed: Vec<_> = closed.map(|it| it.app.unwrap().instance.unwrap()).collect();
    assert_eq!(closed, [sheet.as_str()]);
    assert_ne!(risk, sheet);
}

#[test]
fn the_desk_quits_without_a_program_that_does_not_end() {
    let (desk, chart) = signed_in();
    started(&desk, &chart, "sheet");
    desk.runtime.quit();
    desk.wait(TICK);
    desk.wait(Duration::from_secs(11));
    assert!(!desk.host.take().contains(&Request::Quit));
    desk.wait(Duration::from_secs(1));
    assert!(desk.host.take().contains(&Request::Quit));
}

#[test]
fn signing_out_closes_what_closes_with_the_desk_unless_the_user_is_back() {
    let (desk, chart) = signed_in();
    let sheet = started(&desk, &chart, "sheet");
    sign_out(&desk);
    let closes = AskedNative::Close(sheet, true);
    assert!(desk.processes.asked().contains(&closes));
    sign_in(&desk);
    desk.wait(Duration::from_secs(10));
    assert_eq!(
        desk.processes.asked(),
        [],
        "alice is back, and so is her app"
    );
    sign_out(&desk);
    let asked = desk.processes.asked();
    assert!(asked.contains(&closes), "its windows are asked again");
}

#[test]
fn an_app_that_closes_as_its_user_left_is_not_the_next_users() {
    let one = |manifest: &mut Value| {
        push_natives(manifest);
        let apps = manifest["apps"].as_array_mut().unwrap();
        let sheet = apps.iter_mut().find(|app| app["appId"] == "sheet");
        sheet.unwrap()["native"]["instances"] = json!("one");
    };
    let (desk, chart) = signed_in_to(one);
    let alices = started(&desk, &chart, "sheet");
    assert_eq!(
        open(&desk, &chart, "sheet").ok()["instanceId"],
        alices.as_str()
    );
    sign_out(&desk);
    desk.user.set("bob");
    sign_in(&desk);
    let chart = desk.open("chart");
    desk.processes.asked();
    assert_ne!(started(&desk, &chart, "sheet"), alices);
}
