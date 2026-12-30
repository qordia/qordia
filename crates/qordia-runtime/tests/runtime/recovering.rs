//! Pages that crash or hang, and what brings them back.

use core::time::Duration;

use qordia_core::{InstanceId, Retries};
use qordia_permissions::Command;
use qordia_types::audit_event_v1::AuditType;
use qordia_windows::fakes::Request;
use qordia_windows::{Corner, HostEvent, PageFailure, Spot};
use serde_json::json;

use crate::choosing::{signed_in_with, started, window};
use crate::commands::dock;
use crate::layouts::{CHANNEL, ask, move_to, open};
use crate::slots::{brand, signed_out_shown, welcome};
use crate::support::{Desk, desk, desk_with_sign_in, sign_in};

/// Longer than the first wait, and than a tick.
const SOON: Duration = Duration::from_millis(1500);

pub(crate) fn fail(desk: &Desk, instance: &InstanceId, how: PageFailure) {
    let instance = instance.clone();
    let failed = HostEvent::PageFailed { instance, how };
    desk.runtime.on_host_event(&failed).unwrap();
}

/// The spec and the text of the one window that `requests` make again.
fn rebuilt(requests: &[Request]) -> (InstanceId, Option<Spot>, Option<String>) {
    let [Request::Rebuild(spec, stopped)] = requests else {
        panic!("one window made again: {requests:?}");
    };
    let title = stopped.as_ref().map(|stopped| stopped.title.clone());
    (spec.instance.clone(), spec.spot, title)
}

/// The window of `instance` is made again to say that its app stopped.
fn says_stopped(desk: &Desk, instance: &InstanceId) {
    let (made, _, title) = rebuilt(&desk.serve());
    assert_eq!(&made, instance);
    assert_eq!(title.as_deref(), Some("Blotter stopped working"));
}

#[test]
fn an_app_whose_page_crashed_loads_again_three_times_then_stops() {
    let desk = desk();
    let blotter = open(&desk, "blotter");
    for wait in [1, 2, 4] {
        fail(&desk, &blotter, PageFailure::Ended);
        desk.wait(Duration::from_millis(wait * 1000 - 1));
        assert_eq!(desk.host.take(), [], "not before {wait} s");
        desk.wait(Duration::from_millis(1));
        assert_eq!(desk.host.take(), [Request::Reload(blotter.clone())]);
    }
    fail(&desk, &blotter, PageFailure::Ended);
    // The browser process, which went with the page's.
    fail(&desk, &blotter, PageFailure::BrowserEnded);
    desk.runtime.tick();
    says_stopped(&desk, &blotter);
    let failed = |kind: &&AuditType| **kind == AuditType::PageFailed;
    assert_eq!(desk.audited.types().iter().filter(failed).count(), 5);
    // The page that says so has tries of its own.
    for wait in [1, 2, 4] {
        fail(&desk, &blotter, PageFailure::BrowserEnded);
        desk.wait(Duration::from_secs(wait));
        says_stopped(&desk, &blotter);
    }
    fail(&desk, &blotter, PageFailure::Ended);
    desk.wait(Duration::from_secs(8));
    assert_eq!(desk.host.take(), []);
    // Once its tries no longer count, the app has new ones.
    desk.wait(Duration::from_mins(10));
    desk.runtime.page_starts(&blotter);
    fail(&desk, &blotter, PageFailure::Ended);
    desk.wait(SOON);
    assert_eq!(desk.host.take(), [Request::Reload(blotter)]);
}

#[test]
fn an_app_the_user_loads_again_after_it_stopped_may_stop_as_often() {
    let desk = desk();
    let blotter = open(&desk, "blotter");
    for wait in [1, 2, 4] {
        fail(&desk, &blotter, PageFailure::Ended);
        desk.wait(Duration::from_secs(wait));
    }
    desk.host.take();
    // Its page starts each time, and crashes before it joins the agent.
    for _ in 0..5 {
        fail(&desk, &blotter, PageFailure::Ended);
        desk.runtime.tick();
        says_stopped(&desk, &blotter);
        desk.runtime.page_starts(&blotter);
    }
}

#[test]
fn a_window_is_made_again_once_at_a_time() {
    let desk = desk();
    let blotter = open(&desk, "blotter");
    fail(&desk, &blotter, PageFailure::BrowserEnded);
    desk.wait(SOON);
    assert_eq!(rebuilt(&desk.host.take()).0, blotter);
    fail(&desk, &blotter, PageFailure::BrowserEnded);
    desk.wait(Duration::from_secs(5));
    assert_eq!(desk.host.take(), [], "the first is not done");
    let made = HostEvent::Rebuilt(blotter.clone());
    desk.runtime.on_host_event(&made).unwrap();
    desk.runtime.tick();
    assert_eq!(rebuilt(&desk.host.take()).0, blotter);
}

#[test]
fn a_crashed_page_leaves_the_agent_and_comes_back_on_its_channel() {
    let desk = desk();
    let (blotter, chart) = (desk.joined("blotter"), desk.joined("chart"));
    let join = json!({ "channelId": CHANNEL });
    desk.post(&blotter, "joinUserChannelRequest", &join);
    let state = json!({ "state": { "row": 7 } });
    desk.call(&blotter, Command::SaveAppState, &state).ok();
    desk.sent.take();

    fail(&desk, &blotter, PageFailure::Ended);
    let of_blotter = json!({ "app": { "appId": "blotter" } });
    let found = ask(&desk, &chart, "findInstancesRequest", &of_blotter);
    assert_eq!(found["appIdentifiers"], json!([]), "{found}");

    desk.wait(SOON);
    desk.runtime.fdc3_connect(&blotter, || {}).unwrap();
    let on = ask(&desk, &blotter, "getCurrentChannelRequest", &json!({}));
    assert_eq!(on["channel"]["id"], CHANNEL, "{on}");
    let kept = desk.call(&blotter, Command::GetSavedState, &json!({})).ok();
    assert_eq!(kept, json!({ "row": 7 }));
}

#[test]
fn a_window_is_made_again_where_it_was_when_the_browser_process_ends() {
    let desk = desk();
    let blotter = open(&desk, "blotter");
    move_to(&desk, &blotter, 300, 200);
    // The host reports the page's own process first.
    fail(&desk, &blotter, PageFailure::Ended);
    fail(&desk, &blotter, PageFailure::BrowserEnded);
    desk.wait(SOON);
    let corner = Corner {
        x: 300,
        y: 200,
        dpi: 96,
    };
    let there = (blotter.clone(), Some(Spot::Corner(corner)), None);
    assert_eq!(rebuilt(&desk.serve()), there);
    // Both reports were one failure, so two tries are left.
    for wait in [2, 4] {
        fail(&desk, &blotter, PageFailure::Ended);
        desk.wait(Duration::from_secs(wait));
        assert_eq!(desk.host.take(), [Request::Reload(blotter.clone())]);
    }
}

#[test]
fn a_page_that_crashes_while_its_window_opens_waits_for_the_window() {
    let desk = desk();
    let blotter = desk
        .runtime
        .launch_app(&crate::support::app("blotter"))
        .unwrap();
    desk.host.take();
    fail(&desk, &blotter, PageFailure::Ended);
    desk.wait(SOON);
    assert_eq!(desk.host.take(), []);
    desk.opened(&blotter);
    desk.wait(SOON);
    assert_eq!(desk.host.take(), [Request::Reload(blotter)]);
}

#[test]
fn the_user_decides_about_an_app_that_hangs() {
    let desk = desk();
    let blotter = open(&desk, "blotter");
    let answer = |yes| {
        let instance = blotter.clone();
        let answered = HostEvent::Answered { instance, yes };
        desk.runtime.on_host_event(&answered).unwrap();
    };
    let asked = || {
        fail(&desk, &blotter, PageFailure::Hung);
        desk.host.take()
    };
    let questions = asked();
    let [Request::Ask(instance, question)] = &questions[..] else {
        panic!("one question: {questions:?}");
    };
    assert_eq!(instance, &blotter);
    assert_eq!(question.title, "Blotter is not responding");
    assert_eq!(asked(), [], "one question at a time");
    answer(false);
    desk.wait(Duration::from_secs(59));
    assert_eq!(asked(), [], "they chose to wait");
    desk.wait(Duration::from_secs(1));
    assert_eq!(asked().len(), 1);
    fail(&desk, &blotter, PageFailure::Ended);
    answer(true);
    desk.wait(SOON);
    let reloaded = [Request::Reload(blotter.clone())];
    assert_eq!(desk.host.take(), reloaded, "it came back by itself");
    assert_eq!(asked().len(), 1);
    answer(true);
    desk.runtime.tick();
    assert_eq!(
        rebuilt(&desk.host.take()),
        (blotter.clone(), Some(spot()), None)
    );

    let closed = HostEvent::Closed(blotter.clone());
    desk.runtime.on_host_event(&closed).unwrap();
    desk.host.take();
    answer(true);
    desk.wait(SOON);
    assert_eq!(desk.host.take(), [], "its window is gone");
}

/// Where the fake host opens windows.
fn spot() -> Spot {
    Spot::Corner(crate::support::STATE.corner)
}

#[test]
fn a_module_comes_back_hidden_and_stays_down_once_it_failed_too_often() {
    let (desk, windows) = started(&[dock()]);
    let dock = window(&windows, "acme.dock");
    desk.host.take();
    fail(&desk, &dock, PageFailure::Ended);
    desk.wait(SOON);
    let reloaded = [
        Request::Show(dock.clone(), false),
        Request::Reload(dock.clone()),
    ];
    assert_eq!(desk.host.take(), reloaded);
    for wait in [2, 4] {
        // Nobody is asked about a module.
        fail(&desk, &dock, PageFailure::Hung);
        desk.wait(Duration::from_secs(wait));
        assert_eq!(rebuilt(&desk.serve()[1..]).0, dock);
    }
    fail(&desk, &dock, PageFailure::Ended);
    desk.runtime.tick();
    assert_eq!(desk.host.take(), [Request::Close(dock)]);
    let [(title, _)] = &desk.notifier.take()[..] else {
        panic!("the user is told once");
    };
    assert_eq!(title, "Dock stopped working");
}

#[test]
fn pages_wait_for_someone_to_use_the_desk() {
    let (desk, windows) = signed_in_with(&[dock()]);
    let pages = ["acme.dock", "blotter"].map(|app| window(&windows, app));
    desk.idle();
    desk.host.take();
    for page in &pages {
        fail(&desk, page, PageFailure::Ended);
    }
    desk.wait(SOON);
    assert_eq!(desk.host.take(), []);
    desk.come_back();
    desk.runtime.tick();
    let requests = desk.host.take();
    for page in pages {
        assert!(requests.contains(&Request::Reload(page)), "{requests:?}");
    }
}

#[test]
fn the_empty_workspaces_window_shows_again() {
    let (desk, windows) = signed_in_with(&[welcome()]);
    let home = window(&windows, "acme.welcome");
    for (_, app) in windows.iter().filter(|(_, instance)| *instance != home) {
        let closed = HostEvent::Closed(app.clone());
        desk.runtime.on_host_event(&closed).unwrap();
    }
    let show = |shown| Request::Show(home.clone(), shown);
    assert_eq!(desk.host.take().last(), Some(&show(true)));
    fail(&desk, &home, PageFailure::Ended);
    desk.wait(SOON);
    let reload = Request::Reload(home.clone());
    assert_eq!(desk.host.take(), [show(false), reload, show(true)]);
    fail(&desk, &home, PageFailure::BrowserEnded);
    desk.wait(Duration::from_secs(2));
    let requests = desk.serve();
    assert_eq!(rebuilt(&requests[1..2]).0, home);
    assert_eq!(requests[2..], [show(true)]);
}

#[test]
fn a_strip_of_tabs_loads_again_as_often_as_a_page_may() {
    let desk = desk_with_sign_in();
    let mut retries = Retries::default();
    let mut failed = || {
        let wait = desk.runtime.strip_failed(&mut retries);
        wait.map(|wait| wait.as_secs())
    };
    assert_eq!([failed(), failed(), failed()], [Some(1), Some(2), Some(4)]);
    assert_eq!(failed(), None);
    desk.wait(Duration::from_mins(10));
    assert_eq!(failed(), Some(1));
}

#[test]
fn the_sign_in_page_opens_again_while_nobody_is_signed_in() {
    let desk = desk_with_sign_in();
    desk.runtime.start();
    desk.host.take();
    for wait in [1, 2, 4] {
        desk.runtime.sign_in_page_failed();
        desk.wait(Duration::from_secs(wait));
        assert_eq!(desk.host.take(), [Request::RaiseSignIn]);
    }
    desk.runtime.sign_in_page_failed();
    desk.wait(Duration::from_secs(8));
    assert_eq!(desk.host.take(), []);

    desk.wait(Duration::from_mins(10));
    desk.runtime.sign_in_page_failed();
    sign_in(&desk);
    desk.host.take();
    desk.wait(SOON);
    assert!(!desk.host.take().contains(&Request::RaiseSignIn));
}

#[test]
fn a_sign_in_page_of_a_module_shows_again_once_it_is_made_again() {
    let (desk, page) = signed_out_shown(&[brand()]);
    fail(&desk, &page, PageFailure::BrowserEnded);
    desk.wait(SOON);
    let requests = desk.serve();
    assert_eq!(rebuilt(&requests[..1]).0, page);
    let shown = [Request::Show(page.clone(), true), Request::Focus(page)];
    assert_eq!(requests[1..], shown);
}

#[test]
fn a_page_that_failed_while_the_desk_quit_comes_back_if_the_desk_stays() {
    let desk = desk();
    let blotter = open(&desk, "blotter");
    desk.runtime.quit();
    fail(&desk, &blotter, PageFailure::Ended);
    desk.runtime.on_second_start(&[]);
    desk.host.take();
    desk.wait(Duration::from_secs(1));
    assert_eq!(desk.host.take(), [Request::Reload(blotter)]);
}

#[test]
fn a_desk_that_ends_leaves_its_failed_pages() {
    let desk = desk();
    let blotter = open(&desk, "blotter");
    desk.runtime.quit();
    fail(&desk, &blotter, PageFailure::BrowserEnded);
    // It gives up saving, as no layout ever opened.
    desk.wait(Duration::from_secs(5));
    assert_eq!(desk.host.take(), [Request::ShowApps(false), Request::Quit]);
}
