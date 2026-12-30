//! Tabs from the code of apps, and what the user asks of them.

use std::sync::Arc;

use qordia_core::{ErrorCode, Limit};
use qordia_types::audit_event_v1::ApprovalAnswer;
use qordia_windows::{Out, Position, TabAsk, TitleButton};
use serde_json::Value;

use super::called::{WIDTH, apart, put, snap};
use super::tabs::{frames, with_tabs};
use super::*;
use crate::approvals;
use crate::choosing::{by_app, desk_with_modules, start};
use crate::desk_settings::{set_any, settings_page};
use crate::dressing::{look, pick};
use crate::layouts::CHANNEL;
use crate::support::{Answered, desk_for, fixture_with};

/// The app of `by` makes the window of `instance` a tab of the frame of `onto`.
pub(super) fn tab(
    desk: &Desk,
    by: &InstanceId,
    instance: &InstanceId,
    onto: &InstanceId,
    index: Option<usize>,
) -> Answered {
    let args = json!({ "instanceId": instance.as_str(), "onto": onto.as_str(), "index": index });
    desk.call(by, Command::TabWindow, &args)
}

/// The app of `by` takes the window of `instance` out of its frame.
fn untab(desk: &Desk, by: &InstanceId, instance: &InstanceId, position: &Value) -> Answered {
    let args = json!({ "instanceId": instance.as_str(), "position": position });
    desk.call(by, Command::UntabWindow, &args)
}

/// The user asks `what` of the window of `instance`.
pub(super) fn ask(desk: &Desk, instance: &InstanceId, what: TabAsk) {
    let instance = instance.clone();
    report(desk, &HostEvent::TabAsked { instance, what });
}

/// The user drops the window of `instance` on the title bar of that of `onto`.
fn drop_on(desk: &Desk, instance: &InstanceId, onto: &InstanceId, index: Option<usize>) {
    let window = onto.clone();
    dragged(desk, instance, DragEnd::Onto { window, index });
}

/// The window of `instance` as the dock `dock` has it.
pub(super) fn info(desk: &Desk, dock: &InstanceId, instance: &InstanceId) -> Value {
    let listed = desk.call(dock, Command::ListWindows, &json!({})).ok();
    let mut windows = listed.as_array().unwrap().iter();
    let found = windows.find(|window| window["instanceId"] == instance.as_str());
    found.unwrap().clone()
}

/// The windows that the host has just been asked to bring to the front.
fn focused(desk: &Desk) -> Vec<Request> {
    let mut asked = desk.host.take();
    asked.retain(|request| matches!(request, Request::Focus(_)));
    asked
}

/// The spot that the host puts the window at that has just left its frame.
fn out(desk: &Desk) -> (InstanceId, Out) {
    let served = desk.serve();
    let [Request::Share(_, Some(out))] = &served[..] else {
        panic!("{served:?}");
    };
    out.clone()
}

/// The desk of [`apart`], whose chart is a tab of the frame of the blotter, in front.
pub(super) fn shared() -> (Desk, InstanceId, [InstanceId; 2]) {
    let (desk, dock, windows) = apart();
    let [blotter, chart] = &windows;
    assert_eq!(tab(&desk, &dock, chart, blotter, None).ok(), Value::Null);
    desk.serve();
    (desk, dock, windows)
}

#[test]
fn an_app_makes_tabs_orders_them_and_takes_one_out() {
    let (desk, dock, windows) = shared();
    let [blotter, chart] = &windows;
    assert_eq!(frames(&desk), [(windows.to_vec(), chart.clone())]);
    let both = json!([blotter.as_str(), chart.as_str()]);
    let [behind, front] = [blotter, chart].map(|window| info(&desk, &dock, window));
    assert_eq!((&behind["tabs"], &behind["shown"]), (&both, &json!(false)));
    assert_eq!((&front["tabs"], &front["shown"]), (&both, &json!(true)));
    assert_eq!(front["position"], json!({ "x": 0, "y": 0 }), "the frame's");

    tab(&desk, &dock, chart, blotter, Some(0)).ok();
    let turned = vec![chart.clone(), blotter.clone()];
    assert_eq!(frames(&desk), [(turned.clone(), chart.clone())]);
    // Moving and focusing one does it to their frame.
    put(&desk, blotter, 50, 60);
    let there = json!({ "x": 50, "y": 60 });
    assert_eq!(info(&desk, &dock, chart)["position"], there);
    desk.host.take();
    let args = json!({ "instanceId": blotter.as_str() });
    desk.call(&dock, Command::FocusWindow, &args).ok();
    assert_eq!(frames(&desk), [(turned, blotter.clone())]);
    let asked = desk.host.take();
    assert!(matches!(
        &asked[..],
        [Request::Share(..), Request::Focus(_)]
    ));

    let position = json!({ "x": 300, "y": 200 });
    untab(&desk, &dock, chart, &position).ok();
    assert_eq!(frames(&desk), []);
    let spot = Spot::Position(Position { x: 300, y: 200 });
    assert_eq!(out(&desk), (chart.clone(), Out::At(spot)));
    let alone = info(&desk, &dock, chart);
    assert_eq!(
        (&alone["tabs"], &alone["position"]),
        (&json!([]), &position)
    );
    untab(&desk, &dock, chart, &Value::Null).ok();
    assert_eq!(desk.host.take(), [], "it is out already");
}

#[test]
fn a_window_that_leaves_its_frame_stays_in_reach() {
    for (from, to) in [((0, 0), (32, 32)), ((1300, 1040), (1320, 650))] {
        let (desk, dock, [blotter, chart]) = shared();
        put(&desk, &blotter, from.0, from.1);
        desk.serve();
        untab(&desk, &dock, &chart, &Value::Null).ok();
        let (left, spot) = out(&desk);
        let Out::At(Spot::Corner(corner)) = spot else {
            panic!("{spot:?}")
        };
        assert_eq!((left, corner.x, corner.y), (chart, to.0, to.1));
        assert_eq!(corner.dpi, 96);
    }
}

#[test]
fn the_apps_hear_of_their_tabs() {
    let (desk, dock, [blotter, chart]) = apart();
    desk.event_types();
    tab(&desk, &dock, &chart, &blotter, None).ok();
    let (arranged, turned) = ("window.arranged", "window.stateChanged");
    assert_eq!(desk.event_types(), [arranged, arranged, turned]);
    tab(&desk, &dock, &blotter, &chart, Some(0)).ok();
    assert_eq!(desk.event_types(), [turned, turned]);
    tab(&desk, &dock, &blotter, &chart, Some(1)).ok();
    assert_eq!(desk.event_types(), [arranged, arranged]);
}

#[test]
fn a_tab_that_cannot_be_says_why_and_changes_nothing() {
    let (desk, dock, [blotter, chart]) = apart();
    let refused = |by, instance, onto| tab(&desk, by, instance, onto, None).error().0;
    let gone = InstanceId::parse("00000000-0000-0000-0000-00000000ffff").unwrap();
    assert_eq!(refused(&dock, &chart, &gone), ErrorCode::NotFound);
    assert_eq!(
        refused(&chart, &chart, &blotter),
        ErrorCode::PermissionDenied
    );
    report(&desk, &HostEvent::DragBegan(chart.clone()));
    assert_eq!(refused(&dock, &chart, &blotter), ErrorCode::Conflict);
    let held = untab(&desk, &dock, &chart, &Value::Null).error().0;
    assert_eq!(held, ErrorCode::Conflict);
    desk.host.snap_none();
    assert_eq!(refused(&dock, &chart, &blotter), ErrorCode::Unavailable);
    assert_eq!((frames(&desk), desk.host.take()), (vec![], vec![]));

    let fixed = fixture_with(|desk| desk["apps"][1]["window"]["resizable"] = json!(false));
    let (desk, windows) = start(desk_for(fixed, Arc::default()));
    let dock = open(&desk, "dock");
    let [blotter, chart] = ["blotter", "chart"].map(|id| window(&windows, id));
    for (one, other) in [(&chart, &blotter), (&blotter, &chart)] {
        let refused = tab(&desk, &dock, one, other, None).error();
        assert_eq!(refused.0, ErrorCode::Conflict, "{}", refused.1);
    }
}

#[test]
fn a_frame_has_so_many_tabs() {
    let (desk, _, [_, chart]) = apart();
    let most = Limit::TabsPerFrame.max();
    let mut last = chart.clone();
    for _ in 1..most {
        last = open(&desk, "ladder");
        ask(&desk, &last, TabAsk::Onto(chart.clone()));
    }
    let all = frames(&desk);
    assert_eq!((all[0].0.len(), &all[0].1), (most, &last));
    let dock = open(&desk, "dock");
    let over = tab(&desk, &dock, &dock, &chart, None).error();
    assert_eq!(over.0, ErrorCode::LimitExceeded);
    assert_eq!(frames(&desk), all);
}

#[test]
fn no_app_changes_a_frame_that_has_a_tab_of_another_s() {
    let (desk, dock, [_, chart]) = shared();
    let own = open(&desk, "chart");
    desk.serve();
    let id = chart.as_str();
    let place = json!({ "x": 1, "y": 2 });
    let size = json!({ "width": 300, "height": 200 });
    for (command, mut args) in [
        (Command::MoveWindow, json!({ "position": place })),
        (Command::ResizeWindow, json!({ "size": size })),
        (
            Command::SnapWindow,
            json!({ "to": own.as_str(), "side": "left" }),
        ),
        (Command::UnsnapWindow, json!({})),
        (Command::MinimizeWindow, json!({})),
        (Command::MaximizeWindow, json!({})),
        (Command::RestoreWindow, json!({})),
    ] {
        args["instanceId"] = json!(id);
        let refused = desk.call(&chart, command, &args).error();
        assert_eq!(refused.0, ErrorCode::Conflict, "{command:?}");
        assert_eq!(desk.host.take(), []);
    }
    // It may show its own tab, move it to another frame and close it.
    let args = json!({ "instanceId": id });
    desk.call(&chart, Command::FocusWindow, &args).ok();
    tab(&desk, &chart, &chart, &own, None).ok();
    assert_eq!(
        frames(&desk),
        [(vec![own.clone(), chart.clone()], chart.clone())]
    );
    // All of that frame is its own.
    desk.host.take();
    desk.call(&chart, Command::MinimizeWindow, &args).ok();
    let pressed = Request::Press(chart.clone(), TitleButton::Minimise);
    assert_eq!(desk.serve(), [pressed]);
    for tab in [&own, &chart] {
        let window = info(&desk, &dock, tab);
        let how = (&window["state"], &window["shown"]);
        assert_eq!(how, (&json!("minimized"), &json!(false)));
    }
}

#[test]
fn an_agent_asks_before_it_moves_a_frame_with_a_tab_of_another_s() {
    let desk = approvals::desk();
    let (agent, blotter) = (desk.joined("assistant"), desk.open("blotter"));
    ask(&desk, &agent, TabAsk::Onto(blotter));
    let to = json!({ "instanceId": agent.as_str(), "position": { "x": 5, "y": 5 } });
    let asked = desk.call(&agent, Command::MoveWindow, &to);
    assert!(asked.is_waiting(), "its own window needs no answer");
    ask(&desk, &agent, TabAsk::Out);
    approvals::answer(&desk, ApprovalAnswer::Denied);
    desk.call(&agent, Command::MoveWindow, &to).ok();
}

#[test]
fn a_window_that_becomes_a_tab_leaves_its_group() {
    let (desk, dock, [blotter, chart]) = apart();
    let ladder = open(&desk, "ladder");
    put(&desk, &ladder, 700, 600);
    snap(&desk, &dock, &chart, &blotter, "right").ok();
    desk.serve();
    tab(&desk, &dock, &chart, &ladder, None).ok();
    desk.serve();
    assert_eq!(desk.host.arrangement().groups(), []);
    // The frame joins as one, and its tabs count as beside the blotter.
    snap(&desk, &dock, &ladder, &blotter, "right").ok();
    let beside = &info(&desk, &dock, &blotter)["snapped"];
    assert_eq!(*beside, json!([ladder.as_str(), chart.as_str()]));
    let laid = desk.serve();
    assert!(matches!(&laid[..], [Request::LayOut(put)] if put.len() == 1));
    let there = json!({ "x": WIDTH, "y": 0 });
    for tab in [&ladder, &chart] {
        assert_eq!(info(&desk, &dock, tab)["position"], there);
    }
}

#[test]
fn the_user_asks_things_of_tabs() {
    let (desk, dock, [blotter, chart]) = shared();
    ask(&desk, &blotter, TabAsk::Show);
    assert_eq!(frames(&desk)[0].1, blotter);
    ask(&desk, &blotter, TabAsk::Place(1));
    let turned = vec![chart.clone(), blotter.clone()];
    assert_eq!(frames(&desk)[0].0, turned);
    ask(&desk, &dock, TabAsk::Onto(chart.clone()));
    let three = vec![chart.clone(), blotter.clone(), dock.clone()];
    assert_eq!(frames(&desk), [(three, dock.clone())]);
    ask(&desk, &dock, TabAsk::Out);
    assert_eq!(frames(&desk), [(turned, blotter.clone())]);
    // The host cannot have the blotter there, and says so again when it is out. The user may have dropped it
    // behind the chart.
    desk.host.take();
    for asked in [vec![Request::Focus(blotter.clone())], vec![]] {
        report(&desk, &HostEvent::NotTab(blotter.clone()));
        assert_eq!(frames(&desk), []);
        assert_eq!(focused(&desk), asked);
    }
}

#[test]
fn a_tab_that_the_user_drags_out_is_a_tab_again_where_they_drop_it() {
    let (desk, dock, [blotter, chart]) = shared();
    ask(&desk, &blotter, TabAsk::Drag);
    assert_eq!(frames(&desk), []);
    assert_eq!(out(&desk), (blotter.clone(), Out::Held));

    drop_on(&desk, &blotter, &chart, None);
    let two = vec![chart.clone(), blotter.clone()];
    assert_eq!(frames(&desk), [(two, blotter.clone())]);
    drop_on(&desk, &dock, &blotter, Some(1));
    let three = vec![chart.clone(), dock.clone(), blotter.clone()];
    assert_eq!(frames(&desk), [(three.clone(), dock)]);
    drop_on(&desk, &InstanceId::parse("i-gone").unwrap(), &blotter, None);
    assert_eq!(frames(&desk)[0].0, three);
    desk.host.take();
    drop_on(&desk, &chart, &InstanceId::parse("i-gone").unwrap(), None);
    assert_eq!(frames(&desk)[0].0, three);
    assert_eq!(
        focused(&desk),
        [Request::Focus(chart)],
        "not behind what is gone"
    );
}

#[test]
fn tabs_look_as_the_user_has_it() {
    let manifest = fixture_with(|desk| {
        let icon = json!({ "src": "https://desk.example/chart.png" });
        desk["apps"][1]["icons"] = json!([icon]);
        desk["windows"] = json!({ "tabCloseButtons": false });
    });
    let (desk, windows) = start(desk_with_modules(manifest, &[settings_page()]));
    let (page, chart) = (window(&windows, "acme.settings"), window(&windows, "chart"));
    let how = desk.host.tabbing().unwrap();
    assert!(!how.close_buttons);
    assert_eq!((&*how.text.tabs, &*how.text.with), ("Tabs", "&Tab with"));
    pick(&desk, &chart, Some(CHANNEL));
    let on_tab = || look(&desk, &chart).unwrap().tab;
    let all = on_tab();
    assert_eq!(all.title, "Chart");
    assert_eq!(all.icon.as_deref(), Some("https://desk.example/chart.png"));
    assert_eq!(all.channel.unwrap().0, "Channel 1");

    for (name, value) in [
        ("tabCloseButtons", true),
        ("tabIcons", false),
        ("tabChannels", false),
    ] {
        set_any(&desk, &page, &format!("qordia.desk.{name}"), &json!(value)).ok();
    }
    desk.runtime.tick();
    let none = on_tab();
    assert_eq!((none.icon, none.channel), (None, None));
    assert!(desk.host.tabbing().unwrap().close_buttons);
    set_any(&desk, &page, "qordia.desk.tabs", &json!(false)).ok();
    desk.runtime.tick();
    assert_eq!(desk.host.tabbing(), None);
    drop_on(&desk, &page, &chart, None);
    assert_eq!(frames(&desk), []);
}

#[test]
fn a_tab_whose_others_did_not_open_shows_on_its_own() {
    let next = with_tabs(|_| {}).again();
    let windows = by_app(opened(&next.host.take()).into_iter().cloned().collect());
    let [ladder, blotter] = ["ladder", "blotter"].map(|id| window(&windows, id));
    report(&next, &HostEvent::Closed(ladder));
    next.host.take();
    next.opened(&blotter);
    assert_eq!(next.host.take(), [Request::Show(blotter, true)]);
}
