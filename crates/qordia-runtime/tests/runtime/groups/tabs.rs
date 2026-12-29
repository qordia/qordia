//! Windows that share a frame: how a layout has them, and what becomes of them.

use qordia_core::{ErrorCode, Timestamp};
use qordia_types::workspace_v2::{SavedTabs, WorkspaceSnapshot};
use qordia_workspace::{Documents, Layouts, UserKey};

use super::called::{WIDTH, at, move_group, put, snap};
use super::monitors::monitors;
use super::*;
use crate::choosing::{registry_of, start};
use crate::desk_settings::{set_any, settings_page};
use crate::loading::fixture_manifest;
use crate::support::{desk_for, desk_with, fixture_with};

/// Where the desk of `store` keeps its layouts, and does `what` with them.
fn layouts<T>(desk: &Desk, what: impl FnOnce(&Layouts<'_>) -> T) -> T {
    let documents = Documents {
        store: desk.store.clone(),
        by: "test".into(),
        edited: None,
    };
    what(&Layouts {
        documents: &documents,
        desk: &desk.runtime.manifest().platform().id.clone(),
        user: UserKey::anyone(),
    })
}

/// The layout that `desk` was left with.
fn kept(desk: &Desk) -> WorkspaceSnapshot {
    desk.runtime.quit();
    desk.wait(SAVED);
    layouts(desk, |layouts| {
        let mut choices = layouts.choices(None, |error| panic!("{error}"));
        choices.next().unwrap()
    })
}

/// The id of the window of `app` in `layout`.
fn id(layout: &WorkspaceSnapshot, app: &str) -> String {
    let mut windows = layout.windows.iter();
    let window = windows.find(|window| window.app_id == app).unwrap();
    window.instance_id.clone()
}

/// A desk whose last layout has a ladder and the blotter in one frame, the blotter in front, and the chart
/// snapped to that frame. `change` may make it another.
pub(super) fn with_tabs(change: impl FnOnce(&mut WorkspaceSnapshot)) -> Desk {
    let (desk, _) = snapped();
    let ladder = open(&desk, "ladder");
    move_to(&desk, &ladder, 10, 0);
    let mut layout = kept(&desk);
    let blotter = id(&layout, "blotter");
    layout.tabs = vec![SavedTabs {
        windows: vec![id(&layout, "ladder"), blotter.clone()],
        shown: blotter,
    }];
    change(&mut layout);
    let saved = layouts(&desk, |layouts| {
        layouts.save_session(layout, Timestamp::EPOCH)
    });
    saved.unwrap();
    desk
}

/// The windows of each frame that the host has, and the one in front.
pub(super) fn frames(desk: &Desk) -> Vec<(Vec<InstanceId>, InstanceId)> {
    let arrangement = desk.host.arrangement();
    let frames = arrangement.frames().iter();
    let frames = frames.map(|tabs| (tabs.windows().to_vec(), tabs.shown().clone()));
    frames.collect()
}

#[test]
fn tabs_open_as_the_layout_has_them_and_are_saved_so() {
    let next = with_tabs(|_| {}).again();
    let requests = next.serve();
    let specs = opened(&requests);
    let of = |id| specs.iter().find(|spec| spec.app == app(id)).unwrap();
    let [ladder, blotter, chart] = ["ladder", "blotter", "chart"].map(of);
    assert_eq!(ladder.spot, blotter.spot, "they share a place");
    let tabs = vec![ladder.instance.clone(), blotter.instance.clone()];
    assert_eq!(frames(&next), [(tabs.clone(), blotter.instance.clone())]);
    let arrangement = next.host.arrangement();
    assert!(arrangement.beside(&chart.instance).eq(&tabs));

    let layout = kept(&next);
    let [ladder, blotter, chart] = ["ladder", "blotter", "chart"].map(|app| id(&layout, app));
    assert_eq!(layout.tabs[0].windows, [ladder, blotter.clone()]);
    assert_eq!(layout.tabs[0].shown, blotter);
    let mut group = layout.snapped[0].clone();
    group.sort_unstable();
    let mut front = vec![blotter, chart];
    front.sort_unstable();
    assert_eq!(group, front, "a frame is saved by the one in front");
}

/// The desk of [`with_tabs`], open again, with the ladder and the blotter in one frame, the chart, and the dock
/// in windows of `WIDTH`, the chart to the right of the frame.
fn reopened(change: impl FnOnce(&mut WorkspaceSnapshot)) -> (Desk, InstanceId, [InstanceId; 3]) {
    let (next, opened) = start(desk_on(with_tabs(change).store));
    let [ladder, blotter, chart] = [2, 0, 1].map(|at: usize| opened[at].1.clone());
    for tab in [&ladder, &blotter] {
        put(&next, tab, 0, 0);
    }
    put(&next, &chart, WIDTH, 0);
    let dock = open(&next, "dock");
    (next, dock, [ladder, blotter, chart])
}

#[test]
fn a_frame_snaps_and_moves_as_one_window() {
    let (desk, dock, [ladder, blotter, chart]) = reopened(|_| {});
    let own = snap(&desk, &dock, &blotter, &ladder, "right").error();
    let why = "a window cannot be snapped to its own frame";
    assert_eq!((own.0, &own.1[..]), (ErrorCode::InvalidInput, why));

    // By the tab that the groups do not know it by, to the other side of the chart.
    put(&desk, &chart, 700, 0);
    snap(&desk, &dock, &blotter, &chart, "right").ok();
    let there = vec![(ladder.clone(), at(700 + WIDTH, 0))];
    assert_eq!(desk.host.take(), [Request::LayOut(there)]);
    let arrangement = desk.host.arrangement();
    assert!(arrangement.beside(&chart).eq([&ladder, &blotter]));
    let listed = desk.call(&dock, Command::ListWindows, &json!({})).ok();
    let mut windows = listed.as_array().unwrap().iter();
    let row = windows.find(|window| window["instanceId"] == chart.as_str());
    let both = json!([ladder.as_str(), blotter.as_str()]);
    assert_eq!(row.unwrap()["snapped"], both);
}

#[test]
fn no_app_moves_a_frame_with_a_tab_that_it_may_not_control() {
    // The app of the chart has a tab there too, by which the groups know the frame.
    let same = |layout: &mut WorkspaceSnapshot| {
        let mut windows = layout.windows.iter_mut();
        let ladder = windows.find(|window| window.app_id == "ladder").unwrap();
        "chart".clone_into(&mut ladder.app_id);
    };
    let (desk, dock, [_, _, chart]) = reopened(same);
    let denied = move_group(&desk, &chart, &chart, 700, 50);
    assert_eq!(denied.error().0, ErrorCode::PermissionDenied);
    assert_eq!(desk.host.take(), []);
    move_group(&desk, &dock, &chart, 700, 50).ok();
    assert!(matches!(&desk.host.take()[..], [Request::LayOut(put)] if put.len() == 2));
}

#[test]
fn a_group_comes_back_as_the_user_left_it_by_any_tab_of_a_frame() {
    let (desk, _, [ladder, blotter, chart]) = reopened(|_| {});
    let frame_at = |x, y| [&ladder, &blotter].map(|tab| put(&desk, tab, x, y));
    desk.host.plug(monitors().to_vec());
    frame_at(2120, 50);
    put(&desk, &chart, 2120 + WIDTH, 50);
    still(&desk);
    // Its monitor goes while the chart is minimised, so the group waits for that.
    report(&desk, &HostEvent::Minimised(chart.clone()));
    desk.host.plug(monitors()[..1].to_vec());
    still(&desk);
    frame_at(100, 60);
    let_go(&desk, std::slice::from_ref(&blotter));
    put(&desk, &chart, 100 + WIDTH, 60);
    assert_eq!(still(&desk), []);

    // The system moves the chart, as the monitors change again.
    put(&desk, &chart, 900, 500);
    desk.host.plug(monitors().to_vec());
    // To the left of the chart, as they had it.
    let back = Request::LayOut(vec![(ladder.clone(), at(900 - WIDTH, 500))]);
    assert_eq!(still(&desk), [back]);
}

#[test]
fn a_frame_stays_in_its_group_without_the_window_that_was_in_front() {
    let gone = |layout: &mut WorkspaceSnapshot| {
        let mut windows = layout.windows.iter_mut();
        let blotter = windows.find(|window| window.app_id == "blotter");
        "gone".clone_into(&mut blotter.unwrap().app_id);
    };
    let (next, windows) = start(desk_on(with_tabs(gone).store));
    let [ladder, chart] = ["ladder", "chart"].map(|app| window(&windows, app));
    assert_eq!(frames(&next), []);
    assert!(next.host.arrangement().others(&chart).eq([&ladder]));
}

#[test]
fn tabs_open_as_windows_where_there_are_none() {
    let kept = with_tabs(|_| {}).store;
    let off = fixture_with(|desk| desk["windows"] = json!({ "tabs": false }));
    let (next, windows) = start(desk_for(off, kept.clone()));
    assert_eq!(windows.len(), 3);
    assert_eq!(frames(&next), []);
    let [blotter, chart] = ["blotter", "chart"].map(|app| window(&windows, app));
    assert!(next.host.arrangement().others(&chart).eq([&blotter]));

    // The ladder has a fixed size there, so the blotter has its frame alone.
    let fixed = fixture_with(|desk| {
        let mut apps = desk["apps"].as_array_mut().unwrap().iter_mut();
        let ladder = apps.find(|app| app["appId"] == "ladder").unwrap();
        ladder["window"] = json!({ "resizable": false });
    });
    let (next, windows) = start(desk_for(fixed, kept.clone()));
    assert_eq!(windows.len(), 3);
    assert_eq!(frames(&next), []);

    let next = desk_on(kept);
    next.host.snap_none();
    let (next, windows) = start(next);
    assert_eq!(windows.len(), 3);
    assert_eq!(frames(&next), []);
}

#[test]
fn each_tab_gets_a_window_once_the_user_wants_none() {
    let manifest = fixture_manifest();
    let modules = registry_of(&manifest, &[settings_page()]);
    let (next, windows) = start(desk_with(manifest, modules, with_tabs(|_| {}).store, None));
    let page = window(&windows, "acme.settings");
    set_any(&next, &page, "qordia.desk.snapWindows", &json!(false)).ok();
    still(&next);
    assert_eq!(frames(&next).len(), 1, "they are not snapped");
    set_any(&next, &page, "qordia.desk.tabs", &json!(false)).ok();
    still(&next);
    assert_eq!(frames(&next), []);
}

#[test]
fn a_frame_comes_back_once_from_a_monitor_that_is_gone() {
    let alone = |layout: &mut WorkspaceSnapshot| layout.snapped.clear();
    let (next, windows) = start(desk_on(with_tabs(alone).store));
    let far = 5000;
    for (_, instance) in &windows {
        move_to(&next, instance, far, 0);
    }
    next.host.plug(vec![Monitor {
        name: Some("other".to_owned()),
        ..monitor()
    }]);
    let moved = still(&next)
        .into_iter()
        .filter_map(|request| match request {
            Request::Move(instance, _) => Some(instance),
            _ => None,
        });
    let [ladder, chart] = ["ladder", "chart"].map(|app| window(&windows, app));
    let mut expected = vec![ladder, chart];
    expected.sort_unstable();
    let mut moved: Vec<InstanceId> = moved.collect();
    moved.sort_unstable();
    assert_eq!(moved, expected);
}
