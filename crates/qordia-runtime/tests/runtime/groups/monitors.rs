//! What becomes of a group as the monitors change.

use super::*;

/// Two monitors beside each other, each 2100 by 1080.
pub(super) fn monitors() -> [Monitor; 2] {
    [0, 2100].map(|x| {
        let area = Area {
            x,
            y: 0,
            width: 2100,
            height: 1080,
        };
        Monitor {
            area,
            work: area,
            ..monitor()
        }
    })
}

/// A desk with a group of two on the second of its [`monitors`].
fn beside() -> (Desk, [InstanceId; 2]) {
    let (desk, opened) = started(&[]);
    desk.host.plug(monitors().to_vec());
    let windows = two(&desk, &opened);
    move_to(&desk, &windows[0], 2120, 50);
    move_to(&desk, &windows[1], 2120 + WIDE, 50);
    let_go(&desk, &windows);
    assert_eq!(still(&desk), []);
    (desk, windows)
}

/// The group is put back together as far right on the first monitor as there is room, and stays so.
fn comes_back(desk: &Desk, windows: &[InstanceId; 2], asked: &[Request]) {
    let there = [2100 - 2 * WIDE, 2100 - WIDE];
    let put = windows.iter().cloned().zip(there.map(|x| area(x, 60)));
    assert_eq!(asked, [Request::LayOut(put.collect())]);
    for (window, x) in windows.iter().zip(there) {
        move_to(desk, window, x, 60);
    }
    assert_eq!(still(desk), []);
    assert!(is_together(desk, windows));
}

/// The monitor of the group goes, and the group comes back as one on the other.
fn loses_monitor(desk: &Desk, windows: &[InstanceId; 2]) {
    desk.host.plug(monitors()[..1].to_vec());
    desk.runtime.tick();
    // The system moves one of them.
    move_to(desk, &windows[0], 100, 60);
    assert_eq!(desk.host.take(), []);
    desk.runtime.tick();
    comes_back(desk, windows, &desk.host.take());
}

#[test]
fn a_group_comes_back_as_one_from_a_monitor_that_is_gone() {
    let (desk, windows) = beside();
    loses_monitor(&desk, &windows);
}

#[test]
fn a_group_with_a_window_that_the_system_has_aside_comes_back_as_one() {
    let (desk, windows) = beside();
    let aside = HostEvent::Placed {
        instance: windows[1].clone(),
        corner: Corner {
            x: 2120 + WIDE,
            y: 50,
            dpi: 96,
        },
        size: Size::DEFAULT,
        maximised: false,
        aside: true,
        seen: area(2120 + WIDE, 50),
    };
    report(&desk, &aside);
    assert_eq!(still(&desk), []);
    loses_monitor(&desk, &windows);
}

#[test]
fn a_group_that_was_minimised_as_its_monitor_went_comes_back_as_one() {
    let (desk, windows) = beside();
    for window in &windows {
        report(&desk, &HostEvent::Minimised(window.clone()));
    }
    desk.host.plug(monitors()[..1].to_vec());
    still(&desk);
    // The system puts each of them on the screen by itself.
    move_to(&desk, &windows[0], 100, 60);
    assert_eq!(still(&desk), []);
    move_to(&desk, &windows[1], 900, 200);
    comes_back(&desk, &windows, &still(&desk));
}

#[test]
fn a_group_the_user_moved_since_its_monitor_went_stays_where_it_is() {
    let (desk, windows) = beside();
    report(&desk, &HostEvent::Minimised(windows[1].clone()));
    desk.host.plug(monitors()[..1].to_vec());
    still(&desk);
    move_to(&desk, &windows[0], 100, 60);
    let_go(&desk, &windows[..1]);
    move_to(&desk, &windows[1], 900, 200);
    assert_eq!(still(&desk), []);
    assert_eq!(desk.host.arrangement().groups(), []);
}

#[test]
fn windows_of_a_group_come_back_one_by_one_where_the_host_does_not_take_them() {
    let (desk, windows) = beside();
    desk.host.plug(monitors()[..1].to_vec());
    desk.host.snap_none();
    desk.runtime.tick();
    desk.host.take();
    desk.runtime.tick();
    let back = |instance: &InstanceId| {
        let corner = Corner {
            x: 2100 - WIDE,
            y: 50,
            dpi: 96,
        };
        Request::Move(instance.clone(), Spot::Corner(corner))
    };
    assert_eq!(desk.host.take(), [back(&windows[0]), back(&windows[1])]);
}

#[test]
fn a_group_the_user_has_just_resized_keeps_that_when_the_monitors_change() {
    let (desk, windows) = beside();
    let wider = Area {
        width: STATE.seen.width + 10,
        ..area(2120, 50)
    };
    let resized = HostEvent::Placed {
        instance: windows[0].clone(),
        corner: Corner {
            x: 2120,
            y: 50,
            dpi: 96,
        },
        size: Size::DEFAULT,
        maximised: false,
        aside: false,
        seen: wider,
    };
    report(&desk, &resized);
    move_to(&desk, &windows[1], 2130 + WIDE, 50);
    let_go(&desk, &windows);
    let work = Area {
        height: 1040,
        ..monitors()[1].work
    };
    let [first, second] = monitors();
    desk.host.plug(vec![first, Monitor { work, ..second }]);
    assert_eq!(still(&desk), []);
    assert!(is_together(&desk, &windows));
}

#[test]
fn a_group_waits_for_the_user_to_let_go_before_it_comes_back() {
    let (desk, windows) = beside();
    report(&desk, &HostEvent::DragBegan(windows[0].clone()));
    desk.host.plug(monitors()[..1].to_vec());
    assert_eq!(still(&desk), []);
    let instance = windows[0].clone();
    let end = DragEnd::Nothing;
    report(&desk, &HostEvent::DragEnded { instance, end });
    move_to(&desk, &windows[0], 100, 60);
    desk.runtime.tick();
    comes_back(&desk, &windows, &desk.host.take());
}

#[test]
fn a_group_comes_back_in_the_shape_it_had_last() {
    let (desk, windows) = beside();
    // An app moves one of them while the other is minimised.
    report(&desk, &HostEvent::Minimised(windows[1].clone()));
    move_to(&desk, &windows[0], 20, 50);
    assert_eq!(still(&desk), []);
    let work = Area {
        height: 1040,
        ..monitors()[0].work
    };
    let [first, second] = monitors();
    desk.host.plug(vec![Monitor { work, ..first }, second]);
    assert_eq!(still(&desk), []);
    move_to(&desk, &windows[1], 2120 + WIDE, 50);
    let there = (windows[1].clone(), area(20 + WIDE, 50));
    assert_eq!(still(&desk), [Request::LayOut(vec![there])]);
}

#[test]
fn a_group_across_two_scales_comes_back_at_the_one_it_had() {
    let (desk, windows) = beside();
    // The first lies on a monitor of another scale, and is as large as the other all the same.
    let corner = Corner {
        x: 2120,
        y: 50,
        dpi: 144,
    };
    let moved = HostEvent::Placed {
        instance: windows[0].clone(),
        corner,
        size: Size::DEFAULT,
        maximised: false,
        aside: false,
        seen: area(2120, 50),
    };
    report(&desk, &moved);
    let (shown, scaled) = (windows.to_vec(), windows[1].clone());
    dragged(&desk, &windows[1], DragEnd::LetGo { shown, scaled });
    assert_eq!(still(&desk), []);
    loses_monitor(&desk, &windows);
}
