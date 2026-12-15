//! Giving the team a workspace, and taking it back.

use std::collections::BTreeSet;
use std::sync::Arc;

use qordia_core::InstanceId;
use qordia_permissions::Command;
use qordia_types::ErrorCode;
use qordia_types::audit_event_v1::AuditType;
use qordia_workspace::Member;
use serde_json::{Value, json};

use crate::layouts::{self, saved};
use crate::service::Service;
use crate::support::{Answered, Desk, desk_for, fixture_with, manifest_signing_in};
use crate::sync::{computer_of, sign_out, sync};

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}

/// A service where alice is an admin, bob a trader, and nobody else has a role.
fn service() -> Service {
    let service = Service::default();
    let manages = Some(set(&["trader", "desk-team"]));
    let roles = set(&["desk-team"]);
    service.admit("alice", Member { roles, manages });
    let roles = set(&["trader"]);
    service.admit(
        "bob",
        Member {
            roles,
            manages: None,
        },
    );
    service
}

/// A computer where `user` has signed in, and its dock, which may publish.
fn computer(service: &Service, user: &'static str) -> (Desk, InstanceId) {
    let manifest = manifest_signing_in(|manifest| {
        manifest["auth"]["roles"] = json!({
            "grants": { "trader": ["g-traders"], "desk-team": ["g-desk-team"] },
            "admins": ["desk-team"],
        });
        manifest["apps"][3]["permissions"] = json!(["workspaces.manage", "workspaces.publish"]);
    });
    let desk = computer_of(service, manifest, &[], user);
    sync(&desk).unwrap();
    desk.serve();
    let dock = layouts::open(&desk, "dock");
    (desk, dock)
}

fn publish(desk: &Desk, dock: &InstanceId, args: &Value) -> Answered {
    desk.call(dock, Command::PublishWorkspace, args)
}

/// The workspaces that `dock` lists, and whether each is the team's.
fn listed(desk: &Desk, dock: &InstanceId) -> Vec<(String, bool)> {
    let list = desk.call(dock, Command::ListWorkspaces, &json!({})).ok();
    let list = list.as_array().unwrap().iter();
    list.map(|it| {
        let name = it["name"].as_str().unwrap().to_owned();
        (name, it["team"].as_bool().unwrap())
    })
    .collect()
}

fn team(names: &[&str]) -> Vec<(String, bool)> {
    names.iter().map(|&name| (name.to_owned(), true)).collect()
}

/// What the records say alice published on `desk`, and for which role.
fn audited(desk: &Desk) -> Vec<(String, Option<String>)> {
    let records = desk.audited.records().into_iter();
    let published = records.filter(|record| record.type_ == AuditType::WorkspacePublished);
    let published = published.map(|record| {
        let user = record.user.and_then(|user| user.id);
        assert_eq!(user.as_deref(), Some("alice"));
        let workspace = record.workspace.unwrap();
        (workspace.name, workspace.role)
    });
    published.collect()
}

#[test]
fn a_published_workspace_reaches_those_it_is_for_until_it_is_taken_back() {
    let service = service();
    let (desk, dock) = computer(&service, "alice");
    let for_all = json!({ "name": "Everyone" });
    let for_traders = json!({ "name": "Traders", "role": "trader" });
    for args in [&for_all, &for_traders] {
        saved(&desk, &dock, args["name"].as_str().unwrap());
        let published = publish(&desk, &dock, args);
        assert!(published.is_waiting(), "until the service has it");
        sync(&desk).unwrap();
        published.ok();
    }
    let trader = Some("trader".to_owned());
    let expected = [
        ("Everyone".to_owned(), None),
        ("Traders".to_owned(), trader),
    ];
    assert_eq!(audited(&desk), expected);

    let (trading, trader) = computer(&service, "bob");
    let (other, anyone) = computer(&service, "carol");
    assert_eq!(listed(&trading, &trader), team(&["Everyone", "Traders"]));
    assert_eq!(listed(&other, &anyone), team(&["Everyone"]));

    // A second one replaces the first.
    publish(&desk, &dock, &for_traders);
    let taken_back = desk.call(&dock, Command::UnpublishWorkspace, &for_traders);
    let never_there = desk.call(
        &dock,
        Command::UnpublishWorkspace,
        &json!({ "name": "None" }),
    );
    sync(&desk).unwrap();
    taken_back.ok();
    never_there.ok();
    sync(&trading).unwrap();
    assert_eq!(listed(&trading, &trader), team(&["Everyone"]));
    let own = [
        ("Everyone".to_owned(), false),
        ("Traders".to_owned(), false),
    ];
    assert_eq!(listed(&desk, &dock), own, "the admin's own stay");

    desk.call(&dock, Command::DeleteWorkspace, &for_all).ok();
    assert_eq!(listed(&desk, &dock)[0], ("Everyone".to_owned(), true));
    let teams = publish(
        &desk,
        &dock,
        &json!({ "name": "Everyone", "role": "trader" }),
    );
    assert_eq!(
        teams.error().0,
        ErrorCode::NotFound,
        "the team's, not theirs"
    );
}

#[test]
fn what_cannot_be_published_says_why() {
    let service = service();
    let (desk, dock) = computer(&service, "alice");
    saved(&desk, &dock, "Morning");
    let code = |args: &Value| publish(&desk, &dock, args).error().0;
    assert_eq!(code(&json!({})), ErrorCode::InvalidInput);
    assert_eq!(code(&json!({ "name": "Evening" })), ErrorCode::NotFound);
    let no_role = json!({ "name": "Morning", "role": "boss" });
    assert_eq!(code(&no_role), ErrorCode::NotFound);

    let morning = json!({ "name": "Morning" });
    let chart = layouts::open(&desk, "chart");
    let denied = publish(&desk, &chart, &morning).error();
    assert_eq!(denied.0, ErrorCode::PermissionDenied);

    service.set_down(true);
    let offline = publish(&desk, &dock, &morning);
    sync(&desk).unwrap_err();
    assert_eq!(offline.error().0, ErrorCode::Unavailable);
    service.set_down(false);

    let (trading, trader) = computer(&service, "bob");
    saved(&trading, &trader, "Morning");
    let refused = publish(&trading, &trader, &morning);
    sync(&trading).unwrap();
    assert_eq!(refused.error().0, ErrorCode::PermissionDenied);
    assert!(
        !trading
            .audited
            .types()
            .contains(&AuditType::WorkspacePublished)
    );

    service.forget_roles();
    let read_only = publish(&desk, &dock, &morning);
    sync(&desk).unwrap();
    assert_eq!(read_only.error().0, ErrorCode::NotFound);

    let left = publish(&desk, &dock, &morning);
    sign_out(&desk);
    sync(&desk).unwrap();
    assert_eq!(left.error().0, ErrorCode::Unauthenticated);
}

#[test]
fn once_the_service_is_down_the_rest_do_not_wait_for_it() {
    let service = service();
    let (desk, dock) = computer(&service, "alice");
    saved(&desk, &dock, "Morning");
    sync(&desk).unwrap();
    let asked = [
        json!({ "name": "Morning" }),
        json!({ "name": "Morning", "role": "trader" }),
    ];
    let waiting = asked.map(|args| publish(&desk, &dock, &args));
    let before = service.writes();
    service.fail_at_write();
    sync(&desk).unwrap_err();
    for answer in waiting {
        assert_eq!(answer.error().0, ErrorCode::Unavailable);
    }
    assert_eq!(service.writes(), before + 1);
}

#[test]
fn a_desk_without_a_state_service_has_no_team_to_publish_to() {
    let manifest = fixture_with(|manifest| {
        manifest["apps"][3]["permissions"] = json!(["workspaces.publish"]);
    });
    let desk = desk_for(manifest, Arc::default());
    desk.runtime.start();
    desk.serve();
    let dock = layouts::open(&desk, "dock");
    let refused = publish(&desk, &dock, &json!({ "name": "Morning" })).error();
    assert_eq!(refused.0, ErrorCode::NotFound);
}
