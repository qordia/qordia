//! What a desk that syncs does last, as it ends or its user signs out.

use core::time::Duration;
use std::sync::mpsc::sync_channel;
use std::thread;

use qordia_auth::SecretStore;
use qordia_core::{ErrorCode, InstanceId, lock};
use qordia_permissions::Command;
use qordia_types::audit_event_v1::AuditType;
use qordia_windows::fakes::Request;
use serde_json::json;

use crate::layouts::{SAVED, apps, saved, with_dock};
use crate::service::Service;
use crate::support::{Desk, app, desk, respond, session_entry, sign_in, sign_in_page};
use crate::sync::{THEME, opened, set, state, sync};

/// A desk whose user has just set its theme, which the service does not have yet.
fn changed(service: &Service) -> (Desk, InstanceId) {
    let (desk, chart) = opened(service);
    set(&desk, &chart, "dark", false);
    (desk, chart)
}

fn has_theme(service: &Service) -> bool {
    state(service) == [(THEME.to_owned(), json!("dark"))]
}

fn quits(desk: &Desk) -> bool {
    desk.host.take().contains(&Request::Quit)
}

/// How often a user has signed out.
fn sign_outs(desk: &Desk) -> usize {
    let types = desk.audited.types().into_iter();
    types.filter(|it| *it == AuditType::AuthSignOut).count()
}

/// The run ends without a word, as at logoff, while its sync goes on.
fn logs_off(desk: &Desk) {
    let runtime = &desk.runtime;
    thread::scope(|scope| {
        let ending = scope.spawn(|| runtime.exiting());
        desk.due.recv_timeout(Duration::from_secs(10)).unwrap();
        sync(desk).unwrap();
        ending.join().unwrap();
    });
}

#[test]
fn a_desk_hides_syncs_once_more_and_then_quits() {
    let service = Service::default();
    let (desk, _) = changed(&service);
    desk.runtime.quit();
    assert!(desk.host.take().contains(&Request::ShowApps(false)));
    desk.wait(SAVED);
    assert!(!has_theme(&service) && !quits(&desk));
    sync(&desk).unwrap();
    desk.runtime.tick();
    assert!(has_theme(&service) && quits(&desk));
    // It ended in order, so it does not sync again as the run ends.
    desk.runtime.exiting();
    assert!(desk.due.try_recv().is_err());
}

#[test]
fn a_service_that_is_down_or_silent_holds_the_desk_up_for_three_seconds_at_most() {
    let service = Service::default();
    let (desk, _) = changed(&service);
    desk.runtime.quit();
    desk.wait(SAVED);
    desk.wait(Duration::from_millis(2_999));
    assert!(!quits(&desk));
    desk.wait(Duration::from_millis(1));
    assert!(quits(&desk));

    // One that fails is not waited for, as it could not do better.
    let (down, _) = changed(&service);
    service.set_down(true);
    down.runtime.quit();
    down.wait(SAVED);
    sync(&down).unwrap_err();
    down.runtime.tick();
    assert!(quits(&down));
}

#[test]
fn a_change_that_another_computer_got_ahead_of_syncs_before_the_desk_quits() {
    let service = Service::default();
    let (desk, _) = changed(&service);
    service.race();
    desk.runtime.quit();
    desk.wait(SAVED);
    sync(&desk).unwrap();
    desk.runtime.tick();
    assert!(!has_theme(&service) && !quits(&desk));
    sync(&desk).unwrap();
    desk.runtime.tick();
    assert!(has_theme(&service) && quits(&desk));
}

#[test]
fn a_sync_that_ends_late_is_not_the_last_one_of_the_next_session() {
    let service = Service::default();
    let (desk, _) = changed(&service);
    let (go_on, gate) = sync_channel(1);
    *lock(&service.0.gate) = Some(gate);
    let runtime = &desk.runtime;
    runtime.sign_out();
    runtime.tick();
    thread::scope(|scope| {
        let late = scope.spawn(|| runtime.sync());
        while lock(&service.0.gate).is_some() {
            respond(&desk);
        }
        desk.wait(Duration::from_secs(3));
        desk.wait(Duration::from_secs(1));
        desk.serve();
        sign_in(&desk);
        desk.wait(Duration::from_secs(5));
        desk.serve();
        runtime.quit();
        desk.wait(SAVED);
        assert!(desk.due.try_recv().is_ok(), "it asked for the last sync");
        go_on.send(()).unwrap();
        late.join().unwrap().unwrap();
    });
    runtime.tick();
    assert!(!quits(&desk), "its own last sync is yet to come");
    sync(&desk).unwrap();
    runtime.tick();
    assert!(quits(&desk));
}

#[test]
fn a_desk_started_again_while_it_quits_stays() {
    let service = Service::default();
    let (desk, _) = changed(&service);
    desk.runtime.quit();
    desk.wait(SAVED);
    desk.host.take();
    desk.runtime.on_second_start(&[]);
    assert!(desk.host.take().contains(&Request::ShowApps(true)));
    desk.wait(Duration::from_secs(5));
    assert!(!quits(&desk));
    desk.runtime.launch_app(&app("chart")).unwrap();

    // It quits another time as ever.
    desk.serve();
    desk.runtime.quit();
    desk.wait(SAVED);
    sync(&desk).unwrap();
    desk.runtime.tick();
    assert!(quits(&desk));
    desk.runtime.on_second_start(&[]);
    assert!(
        !desk.host.take().contains(&Request::ShowApps(true)),
        "too late"
    );
}

#[test]
fn a_desk_that_quits_before_its_layout_opens_saves_it_whole() {
    let (desk, dock) = with_dock();
    saved(&desk, &dock, "Morning");
    let morning = json!({ "name": "Morning" });
    desk.call(&dock, Command::RestoreWorkspace, &morning).ok();
    desk.runtime.quit();
    desk.serve();
    desk.wait(SAVED);
    assert!(quits(&desk));
    assert_eq!(apps(&desk.again().serve()), ["blotter", "chart", "dock"]);
}

#[test]
fn a_desk_whose_user_leaves_takes_no_command_but_keeps_what_they_changed() {
    let service = Service::default();
    let (desk, chart) = changed(&service);
    desk.runtime.sign_out();
    let focused = desk.call(
        &chart,
        Command::FocusWindow,
        &json!({ "instanceId": chart.as_str() }),
    );
    assert_eq!(focused.error().0, ErrorCode::Unauthenticated);
    // As an app does when it hears that the desk is being saved.
    set(&desk, &chart, "light", false);
    desk.runtime.tick();
    sync(&desk).unwrap();
    assert_eq!(state(&service), [(THEME.to_owned(), json!("light"))]);
}

#[test]
fn the_user_is_signed_out_once_the_desk_has_synced() {
    let service = Service::default();
    let (desk, _) = changed(&service);
    let entry = session_entry(&desk);
    desk.secrets.save(&entry, &"r1".to_owned().into()).unwrap();
    let answer = sign_in_page(&desk, Command::SignOut);
    assert!(desk.host.take().contains(&Request::ShowApps(false)));
    assert!(
        desk.secrets.load(&entry).unwrap().is_none(),
        "however this ends"
    );
    desk.wait(SAVED);
    assert_eq!(sign_outs(&desk), 0, "the sync needs their session");
    assert!(answer.is_waiting());
    sync(&desk).unwrap();
    desk.runtime.tick();
    assert!(has_theme(&service) && sign_outs(&desk) == 1);
    answer.ok();
    desk.wait(Duration::from_secs(1));
    desk.serve();

    // The next session starts as ever, and can sign out as well.
    sign_in(&desk);
    sync(&desk).unwrap();
    assert_eq!(apps(&desk.serve()), ["blotter", "chart", "chart"]);
    desk.runtime.sign_out();
    desk.wait(SAVED);
    assert_eq!(sign_outs(&desk), 1);
    desk.wait(Duration::from_secs(3));
    assert_eq!(sign_outs(&desk), 2);
}

#[test]
fn the_provider_hears_that_a_user_signed_out_before_the_desk_quits() {
    let service = Service::default();
    let (desk, _) = changed(&service);
    desk.idp.take_revoked();
    desk.runtime.sign_out();
    desk.runtime.quit();
    desk.wait(SAVED);
    sync(&desk).unwrap();
    desk.runtime.tick();
    assert!(desk.idp.take_revoked().len() == 1 && !quits(&desk));
    desk.wait(SAVED);
    assert!(quits(&desk));
}

#[test]
fn what_a_user_changed_last_syncs_as_they_log_off() {
    let service = Service::default();
    let (desk, _) = changed(&service);
    logs_off(&desk);
    assert!(has_theme(&service) && sign_outs(&desk) == 0);
}

#[test]
fn a_desk_opens_as_it_was_when_its_user_logged_off() {
    let desk = desk();
    desk.runtime.start();
    desk.serve();
    desk.open("chart");
    desk.runtime.exiting();
    assert_eq!(apps(&desk.again().serve()), ["blotter", "chart", "chart"]);
}

#[test]
fn a_user_who_signs_out_and_logs_off_at_once_is_signed_out() {
    let service = Service::default();
    let (desk, _) = changed(&service);
    desk.runtime.sign_out();
    logs_off(&desk);
    assert!(has_theme(&service) && sign_outs(&desk) == 1);
}
