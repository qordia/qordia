//! Snapping by the settings and by a window's system menu, and who hears of it.

use qordia_windows::{MenuPick, Side};
use serde_json::Value;

use super::*;
use crate::choosing::{desk_with_modules, heard};
use crate::desk_settings::{set_any, settings_page};
use crate::signing::{manifest_signing_in, sign_in, signed_in_on};

/// What the user picks in the system menu of the window of `instance`: the side of that of `to`.
fn ask(desk: &Desk, instance: &InstanceId, to: &InstanceId, side: Side) {
    let to = to.clone();
    pick(desk, instance, MenuPick::SnapTo { to, side });
}

fn pick(desk: &Desk, instance: &InstanceId, what: MenuPick) {
    let instance = instance.clone();
    report(desk, &HostEvent::Picked { instance, what });
}

/// The windows that pages heard are arranged otherwise, each with those it is snapped to.
fn arranged(desk: &Desk) -> Vec<(Value, Value)> {
    let events = heard(desk).into_iter().map(|(event, _)| event);
    let arranged = events.filter(|event| event["type"] == "window.arranged");
    let window = |event: Value| event["window"].clone();
    let windows = arranged.map(window);
    windows
        .map(|window| (window["instanceId"].clone(), window["snapped"].clone()))
        .collect()
}

#[test]
fn windows_meet_as_the_user_has_it_and_part_once_they_do_not() {
    let (desk, opened) = started(&[settings_page()]);
    let page = window(&opened, "acme.settings");
    let windows = snap_two(&desk, &opened);
    let snapping = desk.host.snapping().unwrap();
    assert_eq!(snapping.distance, 12);
    assert_eq!(snapping.menu.title, "Sna&p to");
    let left = (Side::Left, "To its &left".to_owned());
    assert_eq!(snapping.menu.sides[0], left);
    let set = |setting: &str, value: Value| {
        let setting = format!("qordia.desk.{setting}");
        set_any(&desk, &page, &setting, &value).ok();
        still(&desk);
    };
    set("snapDistance", json!(20));
    assert_eq!(desk.host.snapping().unwrap().distance, 20);
    assert!(is_together(&desk, &windows));

    set("snapWindows", json!(false));
    assert_eq!(desk.host.snapping(), None);
    assert_eq!(desk.host.arrangement().groups(), []);
    // A menu that was open, and a drag that was under way.
    ask(&desk, &windows[0], &windows[1], Side::Right);
    let_go(&desk, &windows);
    assert_eq!(desk.host.arrangement().groups(), []);
    set("snapWindows", json!(true));
    assert!(desk.host.snapping().is_some());
    assert_eq!(desk.host.arrangement().groups(), [], "it is for the user");
}

#[test]
fn a_user_who_signs_out_finds_their_groups_again() {
    let apart = manifest_signing_in(|desk| desk["windows"] = json!({ "snap": false }));
    let desk = desk_with_modules(apart, &[settings_page()]);
    let opened = by_app(signed_in_on(&desk));
    let page = window(&opened, "acme.settings");
    set_any(&desk, &page, "qordia.desk.snapWindows", &json!(true)).ok();
    still(&desk);
    let windows = snap_two(&desk, &opened);
    desk.runtime.sign_out();
    // Its windows are not saved yet.
    desk.runtime.tick();
    assert!(is_together(&desk, &windows));
    desk.wait(SAVED);
    desk.serve();
    sign_in(&desk);
    let requests = desk.serve();
    let again = by_app(super::opened(&requests).into_iter().cloned().collect());
    let windows = ["blotter", "chart"].map(|id| window(&again, id));
    assert!(is_together(&desk, &windows));
}

#[test]
fn those_who_control_windows_hear_which_are_together() {
    let (desk, windows) = snapped();
    let [first, second] = windows.each_ref().map(|window| json!(window.as_str()));
    let together = [
        (first.clone(), json!([second])),
        (second.clone(), json!([first])),
    ];
    assert_eq!(arranged(&desk), together);
    let listed = |desk: &Desk| {
        desk.call(&windows[0], Command::ListWindows, &json!({}))
            .ok()
    };
    assert_eq!(listed(&desk)[0]["snapped"], json!([second]));
    pick(&desk, &windows[1], MenuPick::LeaveGroup);
    assert_eq!(arranged(&desk), [(first, json!([])), (second, json!([]))]);
    assert_eq!(listed(&desk)[0]["snapped"], json!([]));
    assert_eq!(still(&desk), [], "it stays where it is");
    assert_eq!(desk.host.arrangement().groups(), []);
}

#[test]
fn a_window_goes_to_another_from_its_system_menu() {
    let (desk, windows) = snapped();
    let ladder = open(&desk, "ladder");
    move_to(&desk, &ladder, 500, 100);
    desk.host.take();
    ask(&desk, &ladder, &windows[0], Side::Right);
    // No room for it to the right of them on a monitor of 1920, so all go left, and get smaller.
    let requests = desk.host.take();
    let [Request::LayOut(put)] = &requests[..] else {
        panic!("{requests:?}");
    };
    assert_eq!(put.len(), 3);
    assert!(
        put.iter()
            .all(|(_, area)| area.x >= 0 && area.x + area.width.cast_signed() <= 1920)
    );
    let all = [windows[0].clone(), windows[1].clone(), ladder.clone()];
    assert!(is_together(&desk, &all));

    // A window that is minimised is nowhere to go to.
    report(&desk, &HostEvent::Minimised(windows[0].clone()));
    ask(&desk, &ladder, &windows[0], Side::Left);
    assert_eq!(desk.host.take(), []);
    assert!(is_together(&desk, &all));
}
