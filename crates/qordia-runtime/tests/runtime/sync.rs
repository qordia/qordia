//! Keeping the user's documents the same on this computer and in the state service.

use core::time::Duration;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::thread;

use qordia_auth::{IdpError, Report};
use qordia_core::{InstanceId, lock};
use qordia_manifest::Manifest;
use qordia_permissions::Command;
use qordia_runtime::{RuntimeError, StateService};
use qordia_types::state_v1::DocumentKind;
use qordia_workspace::fakes::{document, documents};
use qordia_workspace::{
    Expected, Key, Kind, Owner, Place, PlatformId, StateStore, StoreError, SyncedKind, UserKey,
};
use serde_json::{Value, json};

use crate::choosing::registry_of;
use crate::layouts::{SAVED, apps, open, saved};
use crate::service::Service;
use crate::support::{
    Desk, ISSUER, app, desk_with, manifest_signing_in, manifest_with_sign_in, respond, sign_in,
};

pub(crate) const THEME: &str = "shared/theme";

/// The state of `owner` that syncs.
fn synced(owner: Owner) -> Place {
    Place {
        desk: PlatformId::parse("test-desk").unwrap(),
        owner,
        kind: Kind::Synced(SyncedKind::State),
    }
}

/// The values of the state that the service has of alice, by key.
pub(crate) fn state(service: &Service) -> Vec<(String, Value)> {
    let place = synced(Owner::User(UserKey::of(ISSUER, "alice")));
    let found = documents(&service.0.documents, &place).unwrap().into_iter();
    found
        .map(|(key, document)| (key.to_string(), document.value))
        .collect()
}

fn port(service: &Service) -> Arc<dyn StateService> {
    Arc::new(service.clone())
}

/// The desk on a computer that is new to alice, who has just signed in.
fn computer(service: &Service) -> Desk {
    computer_with(service, &[])
}

/// The desk on a computer that is new to alice, with a module for each manifest in `modules`.
pub(crate) fn computer_with(service: &Service, modules: &[Value]) -> Desk {
    computer_of(service, manifest_with_sign_in(), modules, "alice")
}

/// The desk of `manifest` on a computer that is new to `user`, with a module for each manifest in
/// `modules`.
pub(crate) fn computer_of(
    service: &Service,
    manifest: Manifest,
    modules: &[Value],
    user: &'static str,
) -> Desk {
    let modules = registry_of(&manifest, modules);
    let desk = desk_with(manifest, modules, Arc::default(), [port(service)]);
    desk.user.set(user);
    desk.runtime.start();
    sign_in(&desk);
    desk
}

/// Signs the user of `desk` out, whose last sync is not done in time.
pub(crate) fn sign_out(desk: &Desk) {
    desk.runtime.sign_out();
    desk.wait(SAVED);
    desk.wait(Duration::from_secs(3));
}

/// Syncs `desk` once. Returns whether another sync is due.
pub(crate) fn sync(desk: &Desk) -> Result<bool, StoreError> {
    sync_while(desk, || respond(desk))
}

/// Syncs `desk` once, and does `answer` until that is done.
fn sync_while(desk: &Desk, answer: impl Fn()) -> Result<bool, StoreError> {
    let _edits = desk.due.try_recv();
    let runtime = &desk.runtime;
    thread::scope(|scope| {
        let syncing = scope.spawn(|| runtime.sync());
        while !syncing.is_finished() {
            answer();
        }
        syncing.join().unwrap()
    })?;
    Ok(desk.due.try_recv().is_ok())
}

/// A computer whose desk has opened, with a chart.
pub(crate) fn opened(service: &Service) -> (Desk, InstanceId) {
    let desk = computer(service);
    sync(&desk).unwrap();
    desk.serve();
    let chart = open(&desk, "chart");
    desk.events.take();
    (desk, chart)
}

pub(crate) fn set(desk: &Desk, chart: &InstanceId, value: &str, sensitive: bool) {
    let args = json!({
        "scope": "user", "key": "theme", "value": value, "sensitive": sensitive,
    });
    desk.call(chart, Command::SetState, &args).ok();
}

fn theme(desk: &Desk, chart: &InstanceId) -> Value {
    let args = json!({ "scope": "user", "key": "theme" });
    desk.call(chart, Command::GetState, &args).ok()
}

#[test]
fn a_layout_follows_the_user_to_a_new_computer() {
    let service = Service::default();
    let home = computer(&service);
    sync(&home).unwrap();
    assert_eq!(apps(&home.serve()), ["blotter", "chart"]);
    let dock = open(&home, "dock");
    saved(&home, &dock, "Morning");
    let name = json!({ "name": "Morning" });
    home.call(&dock, Command::SetDefaultWorkspace, &name).ok();
    sync(&home).unwrap();

    let office = computer(&service);
    office.wait(Duration::from_millis(4999));
    assert_eq!(apps(&office.serve()), [""; 0], "it waits for the service");
    let refused = office.runtime.launch_app(&app("chart"));
    assert!(
        matches!(refused, Err(RuntimeError::Unsettled)),
        "{refused:?}"
    );
    sync(&office).unwrap();
    assert_eq!(apps(&office.serve()), ["blotter", "chart", "dock"]);
}

#[test]
fn a_new_computer_does_not_wait_long_for_the_service() {
    let service = Service::default();
    let slow = computer(&service);
    slow.wait(Duration::from_secs(5));
    assert_eq!(apps(&slow.serve()), ["blotter", "chart"]);

    service.set_down(true);
    let offline = computer(&service);
    assert!(matches!(sync(&offline), Err(StoreError::Unavailable(_))));
    assert_eq!(apps(&offline.serve()), ["blotter", "chart"]);

    let no_token = computer(&service);
    let unreachable = || {
        for (id, _) in no_token.idp.take() {
            let error = IdpError::Unreachable("no network".to_owned());
            no_token
                .runtime
                .on_auth_report(Report::Answered(id, Err(error)));
        }
    };
    sync_while(&no_token, unreachable).unwrap_err();
    assert_eq!(apps(&no_token.serve()), ["blotter", "chart"]);
}

#[test]
fn a_place_the_service_refuses_does_not_stop_the_others() {
    let service = Service::default();
    let (desk, chart) = opened(&service);
    service.0.private.store(true, Ordering::SeqCst);
    set(&desk, &chart, "dark", false);
    assert!(matches!(sync(&desk), Err(StoreError::Denied(_))));
    assert_eq!(state(&service), [(THEME.to_owned(), json!("dark"))]);
}

#[test]
fn edits_made_offline_sync_later() {
    let service = Service::default();
    let (desk, chart) = opened(&service);
    service.set_down(true);
    set(&desk, &chart, "dark", false);
    sync(&desk).unwrap_err();
    assert_eq!(state(&service), []);
    service.set_down(false);
    assert!(sync(&desk).unwrap(), "the service tells of the change");
    assert!(!sync(&desk).unwrap(), "and then there is no other");
    assert_eq!(state(&service), [(THEME.to_owned(), json!("dark"))]);
}

#[test]
fn apps_hear_of_state_from_another_computer() {
    let service = Service::default();
    let ((home, there), (office, here)) = (opened(&service), opened(&service));
    set(&home, &there, "dark", false);
    sync(&home).unwrap();
    sync(&office).unwrap();
    let event = json!({
        "type": "state.changed", "scope": "user", "key": "theme", "value": "dark",
    });
    let events = office.events.take();
    let (heard, audience) = events.first().unwrap();
    assert_eq!((events.len(), heard), (1, &event));
    assert!(audience.contains(&here));
    assert_eq!(theme(&office, &here), "dark");

    let of_team = synced(Owner::Team);
    let limits = Key::shared("limits").unwrap();
    let documents = &service.0.documents;
    documents
        .write(&of_team, &limits, &document(1), &Expected::Absent)
        .unwrap();
    sync(&office).unwrap();
    let events = office.events.take();
    let (event, audience) = events.first().unwrap();
    assert_eq!(
        (&event["scope"], &event["key"]),
        (&json!("team"), &json!("limits"))
    );
    assert!(audience.contains(&here));
}

#[test]
fn sensitive_state_stays_when_another_computer_shares_its_key() {
    let service = Service::default();
    let ((home, there), (office, here)) = (opened(&service), opened(&service));
    set(&home, &there, "secret", true);
    sync(&home).unwrap();
    assert_eq!(state(&service), []);
    set(&office, &here, "dark", false);
    sync(&office).unwrap();
    sync(&home).unwrap();
    assert_eq!(theme(&home, &there), "secret");
    set(&home, &there, "new secret", false);
    sync(&home).unwrap();
    assert_eq!(state(&service), [(THEME.to_owned(), json!("dark"))]);
}

#[test]
fn a_sync_under_way_stays_with_its_user() {
    let service = Service::default();
    let (desk, chart) = opened(&service);
    set(&desk, &chart, "dark", false);
    let (go_on, gate) = sync_channel(1);
    *lock(&service.0.gate) = Some(gate);
    let runtime = &desk.runtime;
    thread::scope(|scope| {
        let syncing = scope.spawn(|| runtime.sync());
        while lock(&service.0.gate).is_some() {
            respond(&desk);
        }
        sign_out(&desk);
        desk.wait(Duration::from_secs(1));
        desk.serve();
        desk.user.set("bob");
        sign_in(&desk);
        go_on.send(()).unwrap();
        syncing.join().unwrap().unwrap();
    });
    assert_eq!(state(&service), [(THEME.to_owned(), json!("dark"))]);
    assert_eq!(
        apps(&desk.serve()),
        [""; 0],
        "that was not bob's first sync"
    );
    sync(&desk).unwrap();
    assert_eq!(apps(&desk.serve()), ["blotter", "chart"]);
    sign_out(&desk);
    sync(&desk).unwrap();
    assert!(lock(&service.0.watching).is_none());
}

/// The desk on a computer that is new to alice, whose documents of `kind` go to the first service
/// and the others to the second.
fn computer_with_own(kind: SyncedKind) -> (Desk, [Service; 2]) {
    let manifest = manifest_signing_in(|manifest| {
        manifest["state"]["remote"]["kinds"] = json!({ DocumentKind::from(kind).to_string(): {
            "url": "https://own.acme.example", "scopes": ["documents"],
        } });
    });
    let both = [Service::default(), Service::default()];
    let services = both.each_ref().map(port);
    let modules = registry_of(&manifest, &[]);
    let desk = desk_with(manifest, modules, Arc::default(), services);
    desk.runtime.start();
    sign_in(&desk);
    (desk, both)
}

#[test]
fn a_service_that_does_not_answer_holds_up_no_other_and_its_changes_wake_none() {
    let (desk, [themes, others]) = computer_with_own(SyncedKind::Theme);
    let (go_on, gate) = sync_channel(1);
    *lock(&themes.0.gate) = Some(gate);
    let (runtime, (wake, due)) = (&desk.runtime, sync_channel(1));
    let slept = thread::scope(|scope| {
        scope.spawn(move || runtime.keep_synced(&due));
        while lock(&themes.0.gate).is_some() {
            respond(&desk);
        }
        let mut opened = Vec::new();
        while apps(&opened).len() < 2 {
            respond(&desk);
            opened.extend(desk.serve());
        }
        assert_eq!(apps(&opened), ["blotter", "chart"]);
        go_on.send(()).unwrap();

        let (_never, gate) = sync_channel(1);
        *lock(&others.0.gate) = Some(gate);
        let (go_on, gate) = sync_channel(1);
        go_on.send(()).unwrap();
        *lock(&themes.0.gate) = Some(gate);
        let told = |changed: &SyncSender<()>| changed.try_send(()).is_ok();
        while !lock(&themes.0.watching).as_ref().is_some_and(told) {
            respond(&desk);
        }
        while lock(&themes.0.gate).is_some() {
            respond(&desk);
        }
        let slept = lock(&others.0.gate).take().is_some();
        drop(wake);
        slept
    });
    assert!(slept, "a change at one service woke the other");
}

#[test]
fn a_kind_of_document_goes_to_a_service_of_its_own_and_one_that_is_down_holds_up_no_other() {
    let (desk, [layouts, shared]) = computer_with_own(SyncedKind::Workspace);
    sync(&desk).unwrap();
    desk.serve();
    let (chart, dock) = (open(&desk, "chart"), open(&desk, "dock"));
    set(&desk, &chart, "dark", false);
    saved(&desk, &dock, "Morning");

    layouts.set_down(true);
    let error = sync(&desk).unwrap_err();
    assert!(error.is_down(), "{error}");
    assert_eq!(state(&shared), [(THEME.to_owned(), json!("dark"))]);

    layouts.set_down(false);
    sync(&desk).unwrap();
    let alice = || Owner::User(UserKey::of(ISSUER, "alice"));
    let workspaces = |service: &Service| {
        let place = Place {
            kind: Kind::Synced(SyncedKind::Workspace),
            ..synced(alice())
        };
        documents(&service.0.documents, &place).unwrap().len()
    };
    assert_eq!((workspaces(&layouts), workspaces(&shared)), (1, 0));
    assert_eq!(state(&layouts), []);
}
