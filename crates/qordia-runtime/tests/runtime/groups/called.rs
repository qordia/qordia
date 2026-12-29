//! Snapping from the code of apps.

use qordia_core::{ErrorCode, Limit};
use qordia_windows::Position;
use serde_json::Value;

use super::*;
use crate::choosing::{desk_with_modules, start};
use crate::support::{Answered, fixture_with};

/// How wide and high the user sees each window here.
pub(super) const WIDTH: i32 = 600;
const HEIGHT: u32 = 430;

pub(super) const fn at(x: i32, y: i32) -> Area {
    Area {
        x,
        y,
        width: WIDTH.unsigned_abs(),
        height: HEIGHT,
    }
}

/// The size of its content.
fn size() -> Size {
    Size::new(WIDTH.into(), i64::from(HEIGHT) - 30).unwrap()
}

/// The window of `instance` goes to `x` and `y`, with `WIDTH` and `HEIGHT`.
pub(super) fn put(desk: &Desk, instance: &InstanceId, x: i32, y: i32) {
    desk.happens(&Request::Resize(instance.clone(), size()));
    move_to(desk, instance, x, y);
}

/// A desk with its dock, which controls every window, and with the blotter and the chart apart.
pub(super) fn apart() -> (Desk, InstanceId, [InstanceId; 2]) {
    let (desk, opened) = started(&[]);
    let windows = ["blotter", "chart"].map(|id| window(&opened, id));
    put(&desk, &windows[0], 0, 0);
    put(&desk, &windows[1], 700, 150);
    let dock = open(&desk, "dock");
    (desk, dock, windows)
}

/// The app of `by` snaps the window of `instance` to `side` of that of `to`.
pub(super) fn snap(
    desk: &Desk,
    by: &InstanceId,
    instance: &InstanceId,
    to: &InstanceId,
    side: &str,
) -> Answered {
    let args = json!({ "instanceId": instance.as_str(), "to": to.as_str(), "side": side });
    desk.call(by, Command::SnapWindow, &args)
}

/// The system has snapped the window of `instance` itself, or no longer, at `x` and `y`.
fn system_snaps(desk: &Desk, instance: &InstanceId, (x, y): (i32, i32), aside: bool) {
    let placed = HostEvent::Placed {
        instance: instance.clone(),
        corner: Corner { x, y, dpi: 96 },
        size: size(),
        maximised: false,
        aside,
        seen: at(x, y),
    };
    report(desk, &placed);
}

fn unsnap(desk: &Desk, by: &InstanceId, instance: &InstanceId) -> Answered {
    let args = json!({ "instanceId": instance.as_str() });
    desk.call(by, Command::UnsnapWindow, &args)
}

/// The app of `by` moves the window of `instance` with its group.
pub(super) fn move_group(
    desk: &Desk,
    by: &InstanceId,
    instance: &InstanceId,
    x: i32,
    y: i32,
) -> Answered {
    let position = json!({ "x": x, "y": y });
    let args = json!({ "instanceId": instance.as_str(), "position": position, "group": true });
    desk.call(by, Command::MoveWindow, &args)
}

#[test]
fn an_app_snaps_windows_and_takes_them_apart() {
    let (desk, dock, [blotter, chart]) = apart();
    assert_eq!(
        snap(&desk, &dock, &chart, &blotter, "right").ok(),
        Value::Null
    );
    let there = (chart.clone(), at(WIDTH, 0));
    assert_eq!(desk.serve(), [Request::LayOut(vec![there])]);
    let windows = [blotter.clone(), chart.clone()];
    assert!(is_together(&desk, &windows));
    // Where it is already.
    snap(&desk, &dock, &chart, &blotter, "right").ok();
    assert_eq!(desk.serve(), []);
    // Below it now, still in one group.
    snap(&desk, &dock, &chart, &blotter, "bottom").ok();
    let below = (chart.clone(), at(0, HEIGHT.cast_signed()));
    assert_eq!(desk.serve(), [Request::LayOut(vec![below])]);
    assert!(is_together(&desk, &windows));
    for _ in 0..2 {
        assert_eq!(unsnap(&desk, &dock, &chart).ok(), Value::Null);
        assert_eq!(desk.host.arrangement().groups(), []);
    }
    assert_eq!(still(&desk), [], "it stays where it is");
}

#[test]
fn a_call_has_the_host_report_where_the_windows_are_first() {
    let (desk, dock, [blotter, chart]) = apart();
    desk.host.reported();
    snap(&desk, &dock, &chart, &blotter, "right").ok();
    assert_eq!(desk.host.reported(), [[chart.clone(), blotter.clone()]]);
    desk.serve();
    move_group(&desk, &dock, &blotter, 10, 10).ok();
    assert_eq!(desk.host.reported(), [[blotter.clone(), chart.clone()]]);
    // In vain while the user drags one.
    report(&desk, &HostEvent::DragBegan(blotter.clone()));
    move_group(&desk, &dock, &blotter, 20, 10).error();
    assert_eq!(desk.host.reported(), Vec::<Vec<InstanceId>>::new());
}

#[test]
fn a_snap_that_cannot_be_says_why_and_changes_nothing() {
    let (desk, dock, [blotter, chart]) = apart();
    let ladder = desk.runtime.launch_app(&app("ladder")).unwrap();
    desk.host.take();
    let refused = |by: &InstanceId, one: &InstanceId, to: &InstanceId, side: &str| {
        let (code, message) = snap(&desk, by, one, to, side).error();
        assert_eq!(desk.host.take(), [], "{message}");
        assert_eq!(desk.host.arrangement().groups(), []);
        code
    };
    let code = refused(&blotter, &blotter, &chart, "right");
    assert_eq!(code, ErrorCode::PermissionDenied);
    let code = refused(&blotter, &chart, &blotter, "right");
    assert_eq!(code, ErrorCode::PermissionDenied);
    let code = refused(&dock, &chart, &chart, "right");
    assert_eq!(code, ErrorCode::InvalidInput);
    let code = refused(&dock, &chart, &blotter, "inside");
    assert_eq!(code, ErrorCode::InvalidInput);
    let nobody = InstanceId::parse("00000000-0000-0000-0000-00000000ffff").unwrap();
    assert_eq!(
        refused(&dock, &chart, &nobody, "right"),
        ErrorCode::NotFound
    );
    let snapped = || refused(&dock, &chart, &blotter, "right");
    assert_eq!(
        refused(&dock, &ladder, &chart, "right"),
        ErrorCode::Conflict
    );

    report(&desk, &HostEvent::DragBegan(blotter.clone()));
    assert_eq!(snapped(), ErrorCode::Conflict);
    dragged(&desk, &blotter, DragEnd::Nothing);
    system_snaps(&desk, &chart, (700, 150), true);
    assert_eq!(snapped(), ErrorCode::Conflict);
    system_snaps(&desk, &chart, (700, 150), false);
    let narrow = Area {
        width: 380,
        ..monitor().area
    };
    desk.host.plug(vec![Monitor {
        area: narrow,
        work: narrow,
        ..monitor()
    }]);
    assert_eq!(snapped(), ErrorCode::Conflict);
    desk.host.plug(vec![monitor()]);
    report(&desk, &HostEvent::Minimised(blotter.clone()));
    assert_eq!(snapped(), ErrorCode::Conflict);
    move_to(&desk, &blotter, 0, 0);
    snap(&desk, &dock, &chart, &blotter, "right").ok();
}

#[test]
fn a_desk_whose_windows_do_not_snap_says_so() {
    let apart = fixture_with(|desk| desk["windows"] = json!({ "snap": false }));
    let (desk, opened) = start(desk_with_modules(apart, &[]));
    let [blotter, chart] = ["blotter", "chart"].map(|id| window(&opened, id));
    let dock = open(&desk, "dock");
    let (code, message) = snap(&desk, &dock, &chart, &blotter, "right").error();
    let why = "windows do not snap together on this desk now";
    assert_eq!((code, message.as_str()), (ErrorCode::Unavailable, why));
}

#[test]
fn a_snap_moves_no_window_that_its_app_may_not_control() {
    let (desk, dock, [blotter, chart]) = apart();
    let second = open(&desk, "blotter");
    put(&desk, &second, 0, 600);
    put(&desk, &blotter, 700, 0);
    snap(&desk, &dock, &chart, &blotter, "right").ok();
    desk.serve();
    // Past the chart there is no room, so all would have to go left.
    let denied = snap(&desk, &blotter, &second, &blotter, "right");
    assert_eq!(denied.error().0, ErrorCode::Conflict);
    assert_eq!(desk.serve(), []);
    snap(&desk, &dock, &second, &blotter, "right").ok();
    let [Request::LayOut(put)] = &desk.serve()[..] else {
        panic!("the three did not move")
    };
    assert_eq!(put.len(), 3);
    unsnap(&desk, &blotter, &second).ok();
    // Below it there is.
    snap(&desk, &blotter, &second, &blotter, "bottom").ok();
    assert!(is_together(&desk, &[blotter, chart, second]));
}

#[test]
fn a_group_is_full_at_the_boundary() {
    let (desk, dock, [blotter, _]) = apart();
    let wide = Area {
        width: 100_000,
        ..monitor().area
    };
    desk.host.plug(vec![Monitor {
        area: wide,
        work: wide,
        ..monitor()
    }]);
    let mut last = blotter;
    let mut next = || {
        let ladder = open(&desk, "ladder");
        put(&desk, &ladder, 0, 500);
        let snapped = snap(&desk, &dock, &ladder, &last, "right");
        last = ladder;
        snapped
    };
    for _ in 1..Limit::WindowsPerGroup.max() {
        next().ok();
        desk.serve();
    }
    assert_eq!(next().error().0, ErrorCode::LimitExceeded);
    assert_eq!(desk.host.take(), []);
}

#[test]
fn a_window_moves_with_its_group_if_its_app_controls_all_of_it() {
    let (desk, dock, [blotter, chart]) = apart();
    let alone = Spot::Position(Position { x: 20, y: 30 });
    move_group(&desk, &blotter, &blotter, 20, 30).ok();
    assert_eq!(desk.serve(), [Request::Move(blotter.clone(), alone)]);
    snap(&desk, &dock, &chart, &blotter, "right").ok();
    desk.serve();

    let denied = move_group(&desk, &blotter, &blotter, 0, 0);
    assert_eq!(denied.error().0, ErrorCode::PermissionDenied);
    move_group(&desk, &dock, &chart, 1500, 100).ok();
    // It is where it was asked to be, also out of the work area.
    let both = vec![
        (chart.clone(), at(1500, 100)),
        (blotter.clone(), at(1500 - WIDTH, 100)),
    ];
    assert_eq!(desk.serve(), [Request::LayOut(both)]);
    assert_eq!(still(&desk), []);
    assert!(is_together(&desk, &[blotter.clone(), chart.clone()]));

    report(&desk, &HostEvent::DragBegan(blotter.clone()));
    let held = move_group(&desk, &dock, &chart, 0, 0);
    assert_eq!(held.error().0, ErrorCode::Conflict);
    dragged(&desk, &blotter, DragEnd::Nothing);
    report(&desk, &HostEvent::Minimised(blotter));
    let minimised = move_group(&desk, &dock, &chart, 0, 0);
    assert_eq!(minimised.error().0, ErrorCode::Conflict);
    assert_eq!(desk.host.take(), []);
}

#[test]
fn a_group_keeps_the_scale_of_the_window_that_an_app_moved() {
    let (desk, dock, [blotter, chart]) = apart();
    let right = Area {
        x: 1920,
        ..monitor().area
    };
    let other = Monitor {
        name: Some("right".to_owned()),
        area: right,
        work: right,
        dpi: 192,
    };
    desk.host.plug(vec![monitor(), other]);
    snap(&desk, &dock, &chart, &blotter, "right").ok();
    desk.serve();
    // The chart is then on the other monitor, of another scale.
    move_group(&desk, &dock, &blotter, 1200, 100).ok();
    assert_eq!(desk.host.arrangement().scaled_by(&chart), &blotter);
}

#[test]
fn a_window_that_the_system_snapped_is_in_nobodys_way() {
    let (desk, dock, [blotter, chart]) = apart();
    let ladder = open(&desk, "ladder");
    put(&desk, &ladder, 0, 600);
    snap(&desk, &dock, &chart, &blotter, "right").ok();
    desk.serve();
    system_snaps(&desk, &chart, (WIDTH, 0), true);
    snap(&desk, &dock, &ladder, &blotter, "right").ok();
    let there = (ladder, at(WIDTH, 0));
    assert_eq!(desk.host.take(), [Request::LayOut(vec![there])]);
}

#[test]
fn an_app_takes_no_window_out_of_a_group_that_the_user_drags() {
    let (desk, dock, [blotter, chart]) = apart();
    snap(&desk, &dock, &chart, &blotter, "right").ok();
    desk.serve();
    report(&desk, &HostEvent::DragBegan(blotter.clone()));
    assert_eq!(unsnap(&desk, &dock, &chart).error().0, ErrorCode::Conflict);
    dragged(&desk, &blotter, DragEnd::Nothing);
    assert!(is_together(&desk, &[blotter, chart]));
}
