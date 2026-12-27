//! The desk's extensions: the desk starts each once someone is signed in and its bridge is open,
//! stops it as they sign out, ends one that does not join or that outlives its connection, starts
//! one that failed again while its tries last, and lets it join once, as itself.

use core::time::Duration;
use std::sync::Arc;

use qordia_core::{AppId, Classify};
use qordia_manifest::Manifest;
use qordia_modules::fakes::listed;
use qordia_permissions::Command;
use qordia_runtime::{Caller, TICK};
use qordia_types::ErrorCode;
use qordia_types::audit_event_v1::AuditType;
use serde_json::json;
use tempfile::TempDir;
use url::Url;

use crate::bridge::AS_APP;
use crate::choosing::registry_from;
use crate::signing::{manifest_with_sign_in, sign_in, sign_out, signed_in_on};
use crate::support::{Desk, desk_with};

pub(crate) const PRICER: &str = "acme.pricer";

fn pricer() -> AppId {
    AppId::parse(PRICER).unwrap()
}

/// A desk with the extension `acme.pricer`, whose program is in `folder`, where alice has signed
/// in, and whose bridge is not open yet.
fn closed() -> (Desk, TempDir) {
    let (desk, folder) = with_pricer(manifest_with_sign_in());
    signed_in_on(&desk);
    (desk, folder)
}

/// The desk of `manifest`, not started, with the extension `acme.pricer`, whose program is in
/// `folder`.
pub(crate) fn with_pricer(manifest: Manifest) -> (Desk, TempDir) {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("main.js"), "").unwrap();
    let pricer = json!({"id": PRICER, "version": "1.0.0", "engine": "*", "title": "Pricer",
        "process": {"node": "main.js"}});
    let at = Url::from_directory_path(folder.path()).unwrap();
    let at = at.join("qordia-module.json").unwrap();
    let mut listed = listed(qordia_modules::parse(pricer.to_string().as_bytes(), &at).unwrap());
    listed.entry.extension = true;
    let registry = registry_from(&manifest, vec![listed]);
    (desk_with(manifest, registry, Arc::default(), None), folder)
}

/// The same with its bridge open, and the extension started.
fn running() -> (Desk, TempDir) {
    let (desk, folder) = closed();
    desk.processes.open();
    desk.wait(TICK);
    (desk, folder)
}

fn pids(desk: &Desk) -> Vec<u32> {
    let started = desk.processes.started().into_iter();
    started.map(|(_, pid)| pid).collect()
}

/// The reasons of the audit records of type `kind`.
fn audited(desk: &Desk, kind: AuditType) -> Vec<String> {
    let records = desk.audited.records().into_iter();
    let of_kind = records.filter(|record| record.type_ == kind);
    of_kind.map(|record| record.reason.unwrap()).collect()
}

#[test]
fn an_extension_starts_once_the_bridge_opens_and_stops_as_the_user_signs_out() {
    let (desk, _folder) = closed();
    desk.wait(TICK);
    assert!(pids(&desk).is_empty(), "not before the bridge opens");
    desk.processes.open();
    desk.wait(TICK);
    desk.wait(TICK);
    assert_eq!(desk.processes.started(), [(PRICER.to_owned(), 1001)]);

    sign_out(&desk);
    desk.wait(TICK);
    assert_eq!(desk.processes.stopped(), [1001]);
    sign_in(&desk);
    desk.wait(TICK);
    assert_eq!(pids(&desk), [1001, 1002]);
    let failed = audited(&desk, AuditType::ExtensionFailed);
    assert!(failed.is_empty(), "stopping it is no failure: {failed:?}");
}

#[test]
fn a_failing_extension_starts_again_after_longer_waits_then_stays_stopped() {
    let (desk, _folder) = running();
    for (tries, wait) in [(1, 1), (2, 2), (3, 4)] {
        let pid = *pids(&desk).last().unwrap();
        desk.processes.end(pid, Some(3));
        desk.wait(TICK);
        assert_eq!(pids(&desk).len(), tries, "not before its wait");
        desk.wait(Duration::from_secs(wait));
        assert_eq!(pids(&desk).len(), tries + 1);
    }
    desk.processes.end(1004, Some(3));
    desk.wait(TICK);
    desk.wait(Duration::from_mins(1));
    assert_eq!(pids(&desk).len(), 4, "it stays stopped");
    let failed = audited(&desk, AuditType::ExtensionFailed);
    assert_eq!(failed, ["it ended with exit code 3"; 4]);
    let stopped = audited(&desk, AuditType::ExtensionStopped);
    assert_eq!(stopped.len(), 1);
}

#[test]
fn an_extension_that_does_not_join_or_outlives_its_connection_is_ended() {
    let (desk, _folder) = running();
    desk.wait(Duration::from_secs(15));
    assert_eq!(desk.processes.stopped(), [1001]);
    desk.wait(TICK);
    let failed = audited(&desk, AuditType::ExtensionFailed);
    assert_eq!(failed, ["it did not join the desk within 15 seconds"]);

    desk.wait(Duration::from_secs(1));
    let (program, _) = desk.runtime.bridge_join(&pricer(), AS_APP, |_| {}).unwrap();
    desk.wait(Duration::from_secs(20));
    assert_eq!(desk.processes.stopped(), [1001], "it joined in time");
    desk.runtime.bridge_left(&program);
    desk.wait(Duration::from_secs(5));
    assert_eq!(desk.processes.stopped(), [1001, 1002]);
    desk.wait(TICK);
    let failed = audited(&desk, AuditType::ExtensionFailed);
    assert_eq!(
        failed[1],
        "it ran on after its connection to the desk ended"
    );
}

#[test]
fn an_extension_joins_once_as_itself_with_what_a_module_may_do() {
    let (desk, _folder) = closed();
    let early = desk
        .runtime
        .bridge_join(&pricer(), AS_APP, |_| {})
        .unwrap_err();
    assert_eq!(
        early.code(),
        ErrorCode::NotFound,
        "the desk has not started it"
    );
    desk.processes.open();
    desk.wait(TICK);
    let (program, metadata) = desk.runtime.bridge_join(&pricer(), AS_APP, |_| {}).unwrap();
    assert_eq!(metadata.app_id, PRICER);
    assert_eq!(metadata.title.as_deref(), Some("Pricer"));
    let record = desk.audited.records().pop().unwrap();
    assert_eq!(record.type_, AuditType::BridgeConnected);
    assert_eq!(record.module.unwrap().id.as_deref(), Some(PRICER));
    let again = desk
        .runtime
        .bridge_join(&pricer(), AS_APP, |_| {})
        .unwrap_err();
    assert_eq!(again.code(), ErrorCode::NotFound, "once");

    let caller = Caller::Bridge(program.clone());
    let watching = desk.call_as(&caller, Command::WatchEvents, &json!({}));
    assert!(watching.ok().is_null());
    let refused = desk.call_as(&caller, Command::GetUser, &json!({})).error();
    assert_eq!(
        refused.0,
        ErrorCode::PermissionDenied,
        "for apps: {refused:?}"
    );
    let last = json!({ "key": "last", "value": 101 });
    desk.call_as(&caller, Command::SetState, &last).ok();
    let kept = desk.call_as(&caller, Command::GetState, &json!({ "key": "last" }));
    assert_eq!(kept.ok(), 101);
    let (event, hearing) = desk.bridge.events.take().pop().unwrap();
    assert_eq!(event["value"], 101);
    assert_eq!(hearing, core::slice::from_ref(&program));
    sign_out(&desk);
    let ended = desk.bridge.take_ended();
    assert!(ended.iter().any(|(gone, _)| *gone == program), "{ended:?}");
}

#[test]
fn an_extension_runs_on_while_the_desk_is_locked_and_its_old_connection_cannot_end_the_next() {
    let (desk, _folder) = running();
    let (old, _) = desk.runtime.bridge_join(&pricer(), AS_APP, |_| {}).unwrap();
    desk.idle();
    desk.come_back();
    assert_eq!(desk.processes.stopped(), Vec::<u32>::new(), "locking it");

    sign_out(&desk);
    sign_in(&desk);
    desk.wait(TICK);
    assert_eq!(pids(&desk), [1001, 1002]);
    desk.runtime.bridge_join(&pricer(), AS_APP, |_| {}).unwrap();
    // The bridge tells of the end of the first program's connection after the next joined.
    desk.runtime.bridge_left(&old);
    desk.wait(Duration::from_secs(10));
    assert_eq!(desk.processes.stopped(), [1001]);
}

#[test]
fn an_extension_that_cannot_start_is_tried_again() {
    let (desk, _folder) = closed();
    desk.processes.refuse(Some("no such file"));
    desk.processes.open();
    desk.wait(TICK);
    let failed = audited(&desk, AuditType::ExtensionFailed);
    assert_eq!(failed, ["it could not start: no such file"]);
    desk.processes.refuse(None);
    desk.wait(Duration::from_secs(1));
    assert_eq!(pids(&desk), [1001]);
}

#[test]
fn the_program_of_a_user_who_signed_out_ends_before_the_next_users_starts() {
    let (desk, _folder) = running();
    desk.runtime.sign_out();
    desk.serve();
    desk.user.set("bob");
    sign_in(&desk);
    let late = desk
        .runtime
        .bridge_join(&pricer(), AS_APP, |_| {})
        .unwrap_err();
    assert_eq!(late.code(), ErrorCode::NotFound, "it is alice's");
    desk.wait(TICK);
    assert_eq!(desk.processes.stopped(), [1001]);
    desk.wait(TICK);
    assert_eq!(pids(&desk), [1001, 1002]);
}
