//! Windows that apps hide and show.

use qordia_core::ErrorCode;
use qordia_windows::TabAsk;
use serde_json::Value;

use super::called::{WIDTH, apart, put, snap};
use super::opened::{asked, open_with};
use super::tabbed::{ask, info, shared, tab};
use super::tabs::frames;
use super::*;
use crate::approvals;
use crate::hotkeys::{focus as keyboard, launcher};
use crate::support::Answered;

/// The app of `by` shows the window of `instance`, or hides it.
fn show(desk: &Desk, by: &InstanceId, instance: &InstanceId, shown: bool) -> Answered {
    let args = json!({ "instanceId": instance.as_str(), "shown": shown });
    desk.call(by, Command::ShowWindow, &args)
}

fn focus(desk: &Desk, by: &InstanceId, instance: &InstanceId) -> Answered {
    let args = json!({ "instanceId": instance.as_str() });
    desk.call(by, Command::FocusWindow, &args)
}

#[test]
fn an_app_hides_its_window_and_shows_it_again() {
    let (desk, dock, [blotter, chart]) = apart();
    desk.event_types();
    for shown in [false, true] {
        for asked in [vec![Request::Show(chart.clone(), shown)], Vec::new()] {
            assert_eq!(show(&desk, &chart, &chart, shown).ok(), Value::Null);
            assert_eq!(desk.serve(), asked, "once");
        }
        assert_eq!(info(&desk, &dock, &chart)["shown"], json!(shown));
        let turned = desk.event_types();
        assert!(!turned.is_empty() && turned.iter().all(|one| one == "window.stateChanged"));
    }
    let refused = show(&desk, &chart, &blotter, false).error();
    assert_eq!(refused.0, ErrorCode::PermissionDenied, "not its own");
    let missing = json!({ "instanceId": chart.as_str() });
    let missing = desk.call(&chart, Command::ShowWindow, &missing).error();
    assert_eq!(missing.1, "missing field `shown`");
    assert_eq!(desk.host.take(), []);
}

#[test]
fn a_hidden_window_shows_when_it_is_to_be_in_front() {
    let (desk, dock, [_, chart]) = apart();
    show(&desk, &dock, &chart, false).ok();
    desk.serve();
    focus(&desk, &dock, &chart).ok();
    let front = [
        Request::Show(chart.clone(), true),
        Request::Focus(chart.clone()),
    ];
    assert_eq!(desk.serve(), front);
    assert_eq!(info(&desk, &dock, &chart)["shown"], json!(true));
}

#[test]
fn a_page_hides_its_window_before_the_desk_hears_that_it_opened() {
    let (desk, _, [_, chart]) = apart();
    let with = json!({ "tabWith": chart.as_str() });
    let answer = open_with(&desk, &chart, with);
    let (request, spec) = asked(&desk);
    show(&desk, &spec.instance, &spec.instance, false).ok();
    let hides = Request::Show(spec.instance.clone(), false);
    assert_eq!(desk.host.take(), [hides]);
    desk.happens(&request);
    let opened = answer.ok();
    assert_eq!(
        (&opened["shown"], &opened["tabs"]),
        (&json!(false), &json!([]))
    );
    assert_eq!(desk.host.take(), [], "it stays hidden");
}

#[test]
fn a_window_that_hides_takes_no_keys_with_it() {
    let (desk, opened) = started(&[launcher()]);
    let chart = window(&opened, "chart");
    keyboard(&desk, &chart, true);
    desk.hotkeys.take();
    show(&desk, &chart, &chart, false).ok();
    assert_eq!(desk.hotkeys.take(), [Vec::<String>::new()], "none");
}

#[test]
fn a_tab_that_hides_leaves_its_frame_to_the_others() {
    let (desk, dock, [blotter, chart]) = shared();
    desk.host.take();
    show(&desk, &chart, &chart, false).ok();
    let asked = desk.serve();
    assert_eq!(asked[0], Request::Show(chart.clone(), false), "first");
    assert!(matches!(asked[1..], [Request::Share(_, None)]), "{asked:?}");
    assert_eq!(frames(&desk), []);
    assert_eq!(info(&desk, &dock, &blotter)["shown"], json!(true));
    // As from a menu of the tab that was still open.
    ask(&desk, &chart, TabAsk::Onto(blotter.clone()));
    assert_eq!(frames(&desk), []);

    show(&desk, &chart, &chart, true).ok();
    desk.serve();
    let back = info(&desk, &dock, &chart);
    assert_eq!((&back["tabs"], &back["shown"]), (&json!([]), &json!(true)));
}

#[test]
fn a_snapped_window_that_hides_leaves_its_group() {
    let (desk, dock, [blotter, chart]) = apart();
    snap(&desk, &dock, &chart, &blotter, "right").ok();
    desk.serve();
    assert!(is_together(&desk, &[blotter, chart.clone()]));
    show(&desk, &dock, &chart, false).ok();
    assert_eq!(desk.host.arrangement().groups(), []);
}

#[test]
fn a_window_that_belongs_with_others_does_not_hide_while_the_user_drags() {
    let (desk, dock, [blotter, chart]) = shared();
    let alone = open(&desk, "chart");
    report(&desk, &HostEvent::DragBegan(blotter.clone()));
    desk.host.take();
    let refused = show(&desk, &dock, &chart, false).error();
    assert_eq!(refused.0, ErrorCode::Conflict);
    assert_eq!(desk.host.take(), []);
    assert_eq!(info(&desk, &dock, &chart)["shown"], json!(true));
    show(&desk, &dock, &alone, false).ok();
    assert_eq!(desk.host.take(), [Request::Show(alone, false)]);
}

#[test]
fn a_window_hidden_during_its_drag_joins_nothing() {
    let (desk, dock, windows) = apart();
    let chart = &windows[1];
    put(&desk, chart, WIDTH, 0);
    report(&desk, &HostEvent::DragBegan(chart.clone()));
    show(&desk, &dock, chart, false).ok();
    let (shown, scaled) = (windows.to_vec(), chart.clone());
    let end = DragEnd::LetGo { shown, scaled };
    let instance = chart.clone();
    report(&desk, &HostEvent::DragEnded { instance, end });
    assert_eq!(desk.host.arrangement().groups(), []);
}

#[test]
fn a_hidden_window_is_not_arranged_until_it_shows() {
    let (desk, dock, [blotter, chart]) = apart();
    show(&desk, &dock, &chart, false).ok();
    desk.host.take();
    let one = json!({ "instanceId": chart.as_str() });
    let refused = [
        snap(&desk, &dock, &chart, &blotter, "right"),
        snap(&desk, &dock, &blotter, &chart, "right"),
        tab(&desk, &dock, &chart, &blotter, None),
        tab(&desk, &dock, &blotter, &chart, None),
        desk.call(&dock, Command::MinimizeWindow, &one),
        desk.call(&dock, Command::MaximizeWindow, &one),
        desk.call(&dock, Command::RestoreWindow, &one),
    ];
    for (at, answer) in refused.into_iter().enumerate() {
        let (code, why) = answer.error();
        assert_eq!(code, ErrorCode::Conflict, "{at}");
        assert!(why.contains("is hidden"), "{at}: {why}");
    }
    assert_eq!(desk.host.take(), []);
}

#[test]
fn an_agent_neither_hides_a_window_nor_shows_it() {
    let desk = approvals::desk();
    let agent = desk.joined("assistant");
    let refused = show(&desk, &agent, &agent, false).error();
    assert_eq!(refused.0, ErrorCode::PermissionDenied);
    let dock = desk.open("dock");
    show(&desk, &dock, &agent, false).ok();
    desk.host.take();
    let refused = focus(&desk, &agent, &agent).error();
    assert_eq!(refused.0, ErrorCode::Conflict);
    assert_eq!(desk.host.take(), []);
}
