//! What the runtime has its auditor record.

use std::sync::Arc;

use qordia_audit::fakes::recorded;
use qordia_auth::fakes::MemorySecrets;
use qordia_core::fakes::FakeClock;
use qordia_core::{ErrorCode, Timestamp};
use qordia_permissions::Command;
use qordia_policy::fakes::FakeSource;
use qordia_policy::{Level, PolicyError, Read};
use qordia_runtime::{
    ModuleFolders, Oversight, admit_runtime, load_manifest, load_modules, read_policy,
};
use qordia_types::audit_event_v1::{AuditOutcome, AuditRecord, AuditType};
use qordia_types::manifest_v1::Allowance;
use qordia_windows::{HostEvent, Kind, Protection};
use serde_json::json;
use url::Url;

use crate::choosing::desk_with_modules;
use crate::layouts::opened;
use crate::loading::{NO_COPIES, VERSION, listing, unmanaged, write_module};
use crate::modules::audit;
use crate::support::{desk, fixture, fixture_with, no_fetch, now, sign_in_page, signed_in};

pub(crate) fn clock() -> Arc<FakeClock> {
    Arc::new(FakeClock::new(Timestamp::from_millis(0)))
}

#[test]
fn policy_is_recorded_with_why_it_stops_the_runtime() {
    let (audit, sink) = recorded(clock());
    let machine = json!({"AllowedRuntimeVersions": ">=0.5", "DevToolsEnabled": "no"});
    let read = Read {
        machine: Some(machine),
        user: None,
    };
    admit_runtime(read_policy(&FakeSource(Ok(read))), &VERSION, &audit).unwrap_err();
    let unreadable = PolicyError::Unreadable {
        level: Level::Machine,
        reason: "access denied".to_owned(),
    };
    admit_runtime(read_policy(&FakeSource(Err(unreadable))), &VERSION, &audit).unwrap_err();
    assert_eq!(sink.types(), [AuditType::PolicyApplied; 2]);
    let [refused, unread] = &sink.records()[..] else {
        panic!("two records")
    };
    assert_eq!(refused.outcome, AuditOutcome::Failure);
    assert_eq!(refused.code, Some(ErrorCode::PermissionDenied));
    let settings = &refused.policy.as_ref().unwrap().settings;
    assert_eq!(settings, &["AllowedRuntimeVersions", "DevToolsEnabled"]);
    assert_eq!(unread.code, Some(ErrorCode::Unavailable));
    assert_eq!(unread.policy.as_ref().unwrap().settings, [""; 0]);
    assert!(unread.reason.as_ref().unwrap().contains("access denied"));
}

#[test]
fn a_desk_is_named_in_the_records_once_its_manifest_loads() {
    let (audit, sink) = recorded(clock());
    let policies = unmanaged();
    let oversight = Oversight {
        policies: &policies,
        audit: &audit,
    };
    let bad = fixture("bad/qordia.json");
    now(load_manifest(&bad, oversight, &no_fetch(), NO_COPIES)).unwrap_err();
    let good = fixture("qordia.json");
    let manifest = now(load_manifest(&good, oversight, &no_fetch(), NO_COPIES))
        .unwrap()
        .0;
    let made = [AuditType::ManifestRejected, AuditType::ManifestLoaded];
    assert_eq!(sink.types(), made);
    let [rejected, loaded] = &sink.records()[..] else {
        panic!("two records")
    };
    assert_eq!(rejected.code, Some(ErrorCode::InvalidInput));
    assert_eq!(rejected.desk, None, "no desk is known yet");
    assert_eq!(loaded.desk.as_ref().unwrap().id, manifest.desk_id());
    let url = loaded.manifest.as_ref().unwrap().url.as_deref();
    assert_eq!(url, Some(manifest.location().as_str()));
}

#[test]
fn each_module_is_recorded_loaded_or_left_out() {
    let root = tempfile::tempdir().unwrap();
    write_module(root.path(), "desk/modules/audit", "acme.audit", "*");
    write_module(root.path(), "desk/modules/next", "acme.next", "^0.5.0");
    let modules = json!([{"source": "./modules/audit"}, {"source": "@acme/missing"},
        {"source": "./modules/next"}]);
    let location = Url::from_file_path(root.path().join("desk/qordia.json")).unwrap();
    let desk = listing(&modules).to_string();
    let manifest = qordia_manifest::parse(desk.as_bytes(), &location).unwrap();
    let (audit, sink) = recorded(clock());
    let policies = unmanaged();
    let oversight = Oversight {
        policies: &policies,
        audit: &audit,
    };
    let folders = ModuleFolders {
        own: None,
        pinned: None,
        dev: false,
    };
    let secrets = MemorySecrets::default();
    let (fetch, version) = (no_fetch(), VERSION);
    let loading = load_modules(&manifest, &version, &fetch, folders, oversight, &secrets);
    now(loading);
    let made = [
        AuditType::ModuleRejected,
        AuditType::ModuleRejected,
        AuditType::ModuleLoaded,
    ];
    assert_eq!(sink.types(), made);
    let records = sink.records();
    let module = |at: usize| records[at].module.clone().unwrap();
    assert_eq!(module(0).id, None, "its manifest was never read");
    assert_eq!(module(0).from.as_deref(), Some("@acme/missing"));
    assert_eq!(records[0].code, Some(ErrorCode::NotFound));
    assert_eq!(module(1).id.as_deref(), Some("acme.next"));
    assert_eq!(records[1].code, Some(ErrorCode::InvalidInput));
    assert_eq!(module(2).id.as_deref(), Some("acme.audit"));
    assert_eq!(module(2).version.as_deref(), Some("1.0.0"));
}

#[test]
fn signing_in_and_out_is_recorded_with_who_while_they_are_signed_in() {
    let desk = signed_in();
    desk.idle();
    desk.come_back();
    sign_in_page(&desk, Command::SignOut);
    desk.wait(core::time::Duration::from_secs(5));
    let records = desk.audited.records();
    let session: Vec<_> = records
        .iter()
        .filter(|record| record.type_.to_string().starts_with("auth."))
        .collect();
    let types: Vec<AuditType> = session.iter().map(|record| record.type_).collect();
    let made = [
        AuditType::AuthSignIn,
        AuditType::AuthSessionLocked,
        AuditType::AuthSignIn,
        AuditType::AuthSignOut,
    ];
    assert_eq!(types, made);
    for record in &session {
        let user = record.user.as_ref().unwrap();
        assert_eq!(user.id.as_deref(), Some("alice"), "{:?}", record.type_);
    }
    let after = records
        .iter()
        .skip_while(|r| r.type_ != AuditType::AuthSignOut);
    assert!(after.skip(1).all(|record| record.user.is_none()));
}

#[test]
fn a_refused_call_is_recorded_with_what_it_needs() {
    let desk = desk();
    let (blotter, chart) = (desk.open("blotter"), desk.open("chart"));
    let opened = desk.audited.records().len();
    desk.call(&chart, Command::LaunchApp, &json!({ "appId": "nope" }));
    assert_eq!(desk.audited.records().len(), opened, "a call that fails");
    let args = json!({ "instanceId": chart.to_string() });
    desk.call(&blotter, Command::FocusWindow, &args);
    let records = desk.audited.records();
    let refused = records.last().unwrap();
    assert_eq!(refused.type_, AuditType::PermissionDenied);
    assert_eq!(refused.code, Some(ErrorCode::PermissionDenied));
    let app = refused.app.as_ref().unwrap();
    assert_eq!(app.id, "blotter");
    assert_eq!(app.instance.as_deref(), Some(blotter.as_str()));
    let permission = refused.permission.as_ref().unwrap();
    assert_eq!(
        permission.command.as_deref(),
        Some(Command::FocusWindow.name())
    );
    assert_eq!(permission.needs.as_deref(), Some("windows.manage"));
}

/// The fake host, like one off Windows, cannot keep a window out of captures.
#[test]
fn windows_that_should_stay_out_of_captures_open_and_are_recorded() {
    let mut manifest = fixture_with(|manifest| {
        manifest["apps"][0]["protection"] = json!({ "print": "block" });
    });
    let all = Protection {
        capture: Allowance::Block,
        ..Protection::default()
    };
    manifest.protect(all);
    let desk = desk_with_modules(manifest, &[audit()]);
    desk.runtime.start();
    let requests = desk.host.take();
    let specs = opened(&requests);
    let protections: Vec<_> = specs
        .iter()
        .map(|spec| (spec.app.as_str(), spec.protection))
        .collect();
    let blotter = Protection {
        print: Allowance::Block,
        ..all
    };
    let expected = [("acme.audit", all), ("blotter", blotter), ("chart", all)];
    assert_eq!(protections, expected);

    for spec in specs {
        let already = desk.audited.records().len();
        desk.opened(&spec.instance);
        let records = desk.audited.records().split_off(already);
        let is_it = |record: &&AuditRecord| record.type_ == AuditType::WindowUnprotected;
        let record = records.iter().find(is_it).unwrap();
        assert_eq!(record.code, Some(ErrorCode::Unavailable));
        let module = record.module.as_ref().and_then(|it| it.id.as_deref());
        let app = record.app.as_ref().and_then(|it| it.instance.as_deref());
        match spec.kind {
            Kind::Module => assert_eq!((module, app), (Some("acme.audit"), None)),
            Kind::App => assert_eq!((module, app), (None, Some(spec.instance.as_str()))),
        }
    }
}

#[test]
fn apps_are_recorded_as_their_windows_open_and_close() {
    let desk = desk();
    let blotter = desk.open("blotter");
    let closed = HostEvent::Closed(blotter.clone());
    desk.runtime.on_host_event(&closed).unwrap();
    let made = [AuditType::AppLaunched, AuditType::AppClosed];
    assert_eq!(desk.audited.types(), made);
    for record in desk.audited.records() {
        let app = record.app.unwrap();
        assert_eq!(app.id, "blotter");
        assert_eq!(app.instance.as_deref(), Some(blotter.as_str()));
    }
}
