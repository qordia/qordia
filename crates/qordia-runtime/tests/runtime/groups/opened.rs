//! Windows that apps open beside others.

use qordia_core::ErrorCode;
use qordia_windows::WindowSpec;
use serde_json::Value;

use super::called::{WIDTH, apart, put};
use super::tabs::frames;
use super::*;
use crate::support::Answered;

/// The size that windows open with here.
const SIZE: (u32, u32) = (300, 370);

/// The chart opens a window of `app` at `side` of that of `to`, with content of `size`.
fn open_beside(
    desk: &Desk,
    chart: &InstanceId,
    app: &str,
    (width, height): (u32, u32),
    (to, side): (&InstanceId, &str),
) -> Answered {
    let args = json!({
        "appId": app,
        "size": { "width": width, "height": height },
        "snapTo": { "instanceId": to.as_str(), "side": side },
    });
    desk.call(chart, Command::LaunchApp, &args)
}

/// The window that the desk has just asked for.
pub(super) fn asked(desk: &Desk) -> (Request, WindowSpec) {
    let requests = desk.host.take();
    let [Request::Open(spec)] = &requests[..] else {
        panic!("{requests:?}");
    };
    (requests[0].clone(), (**spec).clone())
}

#[test]
fn a_window_opens_snapped_to_another() {
    let (desk, _, [_, chart]) = apart();
    desk.event_types();
    let answer = open_beside(&desk, &chart, "ladder", SIZE, (&chart, "right"));
    let (request, spec) = asked(&desk);
    let corner = Corner {
        x: 700 + WIDTH,
        y: 150,
        dpi: 96,
    };
    assert_eq!(spec.spot, Some(Spot::Corner(corner)));
    assert_eq!(spec.size, Size::new(300, 370).unwrap());
    let ladder = spec.instance.clone();
    assert!(answer.is_waiting());
    desk.happens(&request);
    assert_eq!(answer.ok()["snapped"], json!([chart.as_str()]));
    assert_eq!(desk.host.take(), [], "it is in place already");
    assert!(is_together(&desk, &[chart.clone(), ladder]));
    let arranged = "window.arranged";
    let types = ["app.launched", arranged, arranged, "window.blurred"];
    assert_eq!(desk.event_types(), types);
}

#[test]
fn a_window_opens_on_its_own_if_it_cannot_be_snapped() {
    let (desk, _, [blotter, chart]) = apart();
    let opens = |answer: &Answered| {
        let (request, spec) = asked(&desk);
        assert_eq!(spec.size, Size::new(300, 370).unwrap());
        assert!(answer.is_waiting());
        (spec.spot.is_some(), request)
    };
    report(&desk, &HostEvent::Minimised(chart.clone()));
    let answer = open_beside(&desk, &chart, "ladder", SIZE, (&chart, "right"));
    let (is_placed, request) = opens(&answer);
    assert!(!is_placed);
    desk.happens(&request);
    assert_eq!(answer.ok()["snapped"], json!([]));

    // The other is gone by the time it is open.
    move_to(&desk, &chart, 0, 0);
    let other = open(&desk, "chart");
    put(&desk, &other, 0, 0);
    let answer = open_beside(&desk, &chart, "ladder", SIZE, (&other, "right"));
    let (is_placed, request) = opens(&answer);
    assert!(is_placed);
    desk.happens(&Request::Close(other));
    desk.happens(&request);
    assert_eq!(answer.ok()["snapped"], json!([]));

    let denied = open_beside(&desk, &chart, "ladder", SIZE, (&blotter, "right"));
    assert_eq!(denied.error().0, ErrorCode::PermissionDenied);
    let both = json!({
        "appId": "ladder",
        "position": { "x": 1, "y": 2 },
        "snapTo": { "instanceId": chart.as_str(), "side": "left" },
    });
    let refused = desk.call(&chart, Command::LaunchApp, &both);
    assert_eq!(refused.error().0, ErrorCode::InvalidInput);
    assert_eq!(desk.host.take(), []);
}

#[test]
fn a_window_opens_on_its_own_if_the_other_is_gone() {
    let (desk, _, [_, chart]) = apart();
    let gone = InstanceId::parse("00000000-0000-0000-0000-00000000ffff").unwrap();
    let answer = open_beside(&desk, &chart, "ladder", SIZE, (&gone, "right"));
    let (request, spec) = asked(&desk);
    assert_eq!(spec.spot, None);
    desk.happens(&request);
    assert_eq!(answer.ok()["snapped"], json!([]));
}

#[test]
fn a_window_gets_smaller_once_if_there_is_no_room() {
    let (desk, _, [_, chart]) = apart();
    let wide = Size::new(1024, 370).unwrap();
    desk.happens(&Request::Resize(chart.clone(), wide));
    move_to(&desk, &chart, 0, 0);
    let beside = (&chart, "right");
    let answer = open_beside(&desk, &chart, "ladder", (1024, 370), beside);
    let (request, spec) = asked(&desk);
    let half = Area {
        width: 960,
        ..area(0, 0)
    };
    assert_eq!(spec.size.width(), half.width);
    desk.happens(&request);
    let [Request::LayOut(put)] = &desk.serve()[..] else {
        panic!("the other makes no room")
    };
    // The new one is there already.
    let widths = put.iter().map(|(id, area)| (id, area.x, area.width));
    assert!(widths.eq([(&chart, 0, half.width)]), "{put:?}");
    assert_eq!(answer.ok()["snapped"], json!([chart.as_str()]));
}

#[test]
fn windows_that_open_at_once_go_past_each_other() {
    let (desk, _, [_, chart]) = apart();
    put(&desk, &chart, 900, 0);
    let answers = [(); 2].map(|()| {
        let answer = open_beside(&desk, &chart, "chart", SIZE, (&chart, "right"));
        (answer, asked(&desk).0)
    });
    for (_, request) in &answers {
        desk.happens(request);
    }
    // All go left, as the second one has no room past the first.
    let [Request::LayOut(put)] = &desk.serve()[..] else {
        panic!("they are on top of each other")
    };
    let mut lefts: Vec<i32> = put.iter().map(|(_, area)| area.x).collect();
    lefts.sort_unstable();
    let first = 1920 - WIDTH - 600;
    assert_eq!(lefts, [first, first + WIDTH, first + WIDTH + 300]);
    let window = answers[1].0.ok();
    assert_eq!(window["snapped"].as_array().unwrap().len(), 2);
    // It answers with where it went, and not with where it opened.
    assert_eq!(window["position"]["x"], json!(first + WIDTH + 300));
}

/// The chart opens a window of the ladder's app as `more` has it.
pub(super) fn open_with(desk: &Desk, chart: &InstanceId, more: Value) -> Answered {
    let mut args = more;
    args["appId"] = json!("ladder");
    desk.call(chart, Command::LaunchApp, &args)
}

#[test]
fn a_window_opens_as_a_tab() {
    let (desk, _, [blotter, chart]) = apart();
    let with = json!({ "tabWith": chart.as_str() });
    let answer = open_with(&desk, &chart, with.clone());
    let (request, spec) = asked(&desk);
    assert!(spec.tab, "it opens hidden");
    assert_eq!(frames(&desk), [], "the chart shows until it is open");
    desk.happens(&request);
    let window = answer.ok();
    let ladder = spec.instance.as_str();
    assert_eq!(window["tabs"], json!([chart.as_str(), ladder]));
    assert_eq!(window["position"], json!({ "x": 700, "y": 150 }));
    let all = desk.serve();
    assert!(matches!(&all[..], [Request::Share(..)]), "{all:?}");

    let beside = json!({ "instanceId": chart.as_str(), "side": "left" });
    for (option, value) in [
        ("position", json!({ "x": 1, "y": 2 })),
        ("size", json!({ "width": 300, "height": 200 })),
        ("snapTo", beside),
    ] {
        let mut both = with.clone();
        both[option] = value;
        let refused = open_with(&desk, &chart, both).error();
        assert_eq!(refused.0, ErrorCode::InvalidInput);
    }
    let denied = open_with(&desk, &chart, json!({ "tabWith": blotter.as_str() }));
    assert_eq!(denied.error().0, ErrorCode::PermissionDenied);
    assert_eq!(desk.host.take(), []);
}

#[test]
fn a_window_that_cannot_be_a_tab_shows_on_its_own() {
    let (desk, _, [_, chart]) = apart();
    let gone = "00000000-0000-0000-0000-00000000ffff";
    let answer = open_with(&desk, &chart, json!({ "tabWith": gone }));
    let (request, spec) = asked(&desk);
    assert!(!spec.tab);
    desk.happens(&request);
    assert_eq!(answer.ok()["tabs"], json!([]));

    // The chart is gone by the time the ladder is open.
    let other = open(&desk, "chart");
    desk.host.take();
    let answer = open_with(&desk, &chart, json!({ "tabWith": other.as_str() }));
    let (request, spec) = asked(&desk);
    desk.happens(&Request::Close(other));
    desk.happens(&request);
    let window = answer.ok();
    assert_eq!(
        (&window["tabs"], &window["shown"]),
        (&json!([]), &json!(true))
    );
    assert_eq!(desk.host.take(), [Request::Show(spec.instance, true)]);
}
