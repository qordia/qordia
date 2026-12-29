//! Windows that are snapped together: which are, and how they come back.

mod asked;
mod monitors;

use qordia_core::InstanceId;
use qordia_permissions::Command;
use qordia_windows::fakes::{Request, monitor};
use qordia_windows::{Area, Corner, DragEnd, HostEvent, Monitor, Size, Spot};
use serde_json::json;

use crate::choosing::{by_app, started, window};
use crate::layouts::{SAVED, move_to, open, opened, saved};
use crate::support::{Desk, STATE, app, desk_on};

/// How wide and high the user sees a window that opens as large as windows do by default.
const WIDE: i32 = 1024;
const HIGH: i32 = 798;

const fn area(x: i32, y: i32) -> Area {
    Area { x, y, ..STATE.seen }
}

fn report(desk: &Desk, event: &HostEvent) {
    desk.runtime.on_host_event(event).unwrap();
}

/// The user's drag of the window of `instance` ends as `end` says.
fn dragged(desk: &Desk, instance: &InstanceId, end: DragEnd) {
    let instance = instance.clone();
    report(desk, &HostEvent::DragBegan(instance.clone()));
    report(desk, &HostEvent::DragEnded { instance, end });
}

/// The user lets go of the first of `windows` where it is, and sees them all.
fn let_go(desk: &Desk, windows: &[InstanceId]) {
    let (shown, scaled) = (windows.to_vec(), windows[0].clone());
    dragged(desk, &windows[0], DragEnd::LetGo { shown, scaled });
}

/// A desk whose two windows the user has snapped together, one under the other.
fn snapped() -> (Desk, [InstanceId; 2]) {
    let (desk, opened) = started(&[]);
    let windows = snap_two(&desk, &opened);
    (desk, windows)
}

/// The two windows of `opened`, both as large as windows are by default.
fn two(desk: &Desk, opened: &[(String, InstanceId)]) -> [InstanceId; 2] {
    let windows = ["blotter", "chart"].map(|id| window(opened, id));
    let resized = HostEvent::Resized {
        instance: windows[0].clone(),
        size: Size::DEFAULT,
        maximised: false,
        seen: area(10, 0),
    };
    report(desk, &resized);
    windows
}

/// The user snaps the two windows of `opened` together, one under the other.
fn snap_two(desk: &Desk, opened: &[(String, InstanceId)]) -> [InstanceId; 2] {
    let windows = two(desk, opened);
    move_to(desk, &windows[0], 10, 0);
    move_to(desk, &windows[1], 10, HIGH);
    let_go(desk, &windows);
    assert!(is_together(desk, &windows));
    windows
}

/// Whether the host has `windows` as one group, and no other.
fn is_together(desk: &Desk, windows: &[InstanceId]) -> bool {
    let arrangement = desk.host.arrangement();
    let [group] = arrangement.groups() else {
        return false;
    };
    group.iter().eq(windows)
}

/// Lets the windows be still, and answers what the host is asked for meanwhile.
fn still(desk: &Desk) -> Vec<Request> {
    desk.host.take();
    (0..3).for_each(|_| desk.runtime.tick());
    desk.host.take()
}

#[test]
fn a_window_leaves_its_group_when_freed_moved_away_or_closed() {
    let (desk, windows) = snapped();
    dragged(&desk, &windows[1], DragEnd::Freed);
    assert_eq!(desk.host.arrangement().groups(), []);

    let (desk, windows) = snapped();
    move_to(&desk, &windows[1], 10, HIGH + 200);
    desk.runtime.tick();
    assert!(is_together(&desk, &windows), "it may still move");
    assert_eq!(still(&desk), []);
    assert_eq!(desk.host.arrangement().groups(), []);

    let (desk, windows) = snapped();
    report(&desk, &HostEvent::Closed(windows[0].clone()));
    assert_eq!(desk.host.arrangement().groups(), []);
}

#[test]
fn a_group_is_left_alone_while_the_user_has_hold_of_a_window() {
    let (desk, windows) = snapped();
    report(&desk, &HostEvent::DragBegan(windows[1].clone()));
    move_to(&desk, &windows[1], 10, HIGH + 200);
    assert_eq!(still(&desk), []);
    assert!(is_together(&desk, &windows));
    // They take it back.
    move_to(&desk, &windows[1], 10, HIGH);
    let instance = windows[1].clone();
    let end = DragEnd::Nothing;
    report(&desk, &HostEvent::DragEnded { instance, end });
    assert_eq!(still(&desk), []);
    assert!(is_together(&desk, &windows));
}

#[test]
fn windows_a_pixel_apart_are_put_together_once() {
    let (desk, windows) = snapped();
    assert_eq!(still(&desk), []);
    move_to(&desk, &windows[1], 10, HIGH + 1);
    let closed = Area {
        height: HIGH.unsigned_abs() + 1,
        ..area(10, 0)
    };
    let put = [Request::LayOut(vec![(windows[0].clone(), closed)])];
    assert_eq!(still(&desk), put, "the host leaves it there");
    assert_eq!(still(&desk), []);
    assert!(is_together(&desk, &windows));
    // After the user moved it, it may go.
    let_go(&desk, &windows);
    assert_eq!(still(&desk), put);
}

#[test]
fn a_group_with_a_minimised_window_stays_as_it_is() {
    let (desk, windows) = snapped();
    report(&desk, &HostEvent::Minimised(windows[0].clone()));
    move_to(&desk, &windows[1], 10, HIGH + 200);
    assert_eq!(still(&desk), []);
    assert!(is_together(&desk, &windows));
}

#[test]
fn a_group_is_saved_and_opens_again_as_one() {
    let (first, _) = snapped();
    let alone = open(&first, "ladder");
    move_to(&first, &alone, 1200, 0);
    first.runtime.quit();
    first.wait(SAVED);
    let next = first.again();
    let requests = next.host.take();
    let specs = by_app(opened(&requests).into_iter().cloned().collect());
    let group = ["blotter", "chart"].map(|id| window(&specs, id));
    assert!(is_together(&next, &group));
    // One opens, and later the other.
    next.opened(&group[0]);
    move_to(&next, &group[0], 10, 0);
    assert_eq!(still(&next), []);
    next.opened(&group[1]);
    move_to(&next, &group[1], 10, HIGH);
    assert_eq!(still(&next), []);
    assert!(is_together(&next, &group));
}

/// Where the blotter and the chart of the layout of `first` open on a monitor of 900 by 800, if windows
/// snap there.
fn on_a_small_monitor(first: &Desk, snaps: bool) -> Vec<(Option<Spot>, Size)> {
    let small = Area {
        x: 0,
        y: 0,
        width: 900,
        height: 800,
    };
    let next = desk_on(first.store.clone());
    next.host.plug(vec![Monitor {
        area: small,
        work: small,
        ..monitor()
    }]);
    if !snaps {
        next.host.snap_none();
    }
    next.runtime.start();
    let requests = next.serve();
    let groups = next.host.arrangement().groups().len();
    assert_eq!(groups, usize::from(snaps));
    let specs = opened(&requests).into_iter();
    specs.map(|spec| (spec.spot, spec.size)).collect()
}

#[test]
fn a_group_opens_smaller_on_a_smaller_monitor() {
    let (first, _) = snapped();
    first.runtime.quit();
    first.wait(SAVED);
    let at = |y, height| {
        let corner = Corner { x: 0, y, dpi: 96 };
        (Some(Spot::Corner(corner)), Size::new(900, height).unwrap())
    };
    // Each 400 high, its title bar with it.
    let together = on_a_small_monitor(&first, true);
    assert_eq!(together, [at(0, 370), at(400, 370)]);
    // Off Windows, each opens as it does alone.
    let apart = on_a_small_monitor(&first, false);
    assert_eq!(apart, [at(0, 768), at(2, 768)]);
}

#[test]
fn a_workspace_opens_with_its_groups_in_place_of_the_ones_there() {
    let (desk, windows) = snapped();
    let dock = open(&desk, "dock");
    saved(&desk, &dock, "Morning");
    let morning = json!({ "name": "Morning" });
    desk.call(&dock, Command::RestoreWorkspace, &morning).ok();
    let requests = desk.serve();
    let specs = opened(&requests).into_iter();
    let again: Vec<InstanceId> = specs
        .filter(|spec| spec.app != app("dock"))
        .map(|spec| spec.instance.clone())
        .collect();
    assert!(again.len() == 2 && !again.contains(&windows[0]));
    assert!(is_together(&desk, &again));
}
