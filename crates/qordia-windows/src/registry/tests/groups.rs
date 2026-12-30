//! Which windows the registry has together, as the user drags them and they come and go.

use super::*;
use crate::event::DragEnd;

/// A registry with `count` open windows, each a window's width to the right of the one before, with
/// their instances.
fn row(count: i32) -> (WindowRegistry, Vec<InstanceId>) {
    let (mut registry, ids) = (WindowRegistry::new(), SequentialIdGen::new());
    let open = |n: i32| {
        let instance = registry.reserve(&app("chart"), &ids).unwrap();
        registry.apply(&opened(&instance)).unwrap();
        registry.apply(&moved(&instance, n * 1024)).unwrap();
        instance
    };
    let instances = (0..count).map(open).collect();
    (registry, instances)
}

fn others(registry: &WindowRegistry, instance: &InstanceId) -> usize {
    registry.arrangement().others(instance).count()
}

/// Looks at the groups, with the windows where the registry has them.
fn settle(registry: &mut WindowRegistry) {
    let open = registry.open_windows();
    let shown = open.filter(|window| !window.state.is_away());
    let places = shown.map(|window| (window.instance, window.state.seen));
    let places = places.collect();
    registry.settle(&places);
}

#[test]
fn a_window_the_user_drags_joins_what_it_touches_or_leaves() {
    let (mut registry, windows) = row(4);
    let ended = HostEvent::DragEnded {
        instance: windows[1].clone(),
        end: DragEnd::Freed,
    };
    assert_eq!(registry.apply(&ended), Ok(Change::Ignored));
    let began = HostEvent::DragBegan(windows[1].clone());
    assert_eq!(registry.apply(&began), Ok(Change::Ignored));
    // The last one is on another desktop.
    let shown = windows[..3].to_vec();
    let scaled = windows[2].clone();
    let let_go = DragEnd::LetGo { shown, scaled };
    registry.dragged(&windows[2], &let_go, &[]).unwrap();
    registry.dragged(&windows[1], &let_go, &[]).unwrap();
    assert_eq!(others(&registry, &windows[1]), 2);
    let scaled_by = |registry: &WindowRegistry| {
        let arrangement = registry.arrangement();
        arrangement.scaled_by(&windows[0]).clone()
    };
    assert_eq!(scaled_by(&registry), windows[2]);
    registry
        .dragged(&windows[1], &DragEnd::Nothing, &[])
        .unwrap();
    assert_eq!(others(&registry, &windows[1]), 2);
    registry.dragged(&windows[0], &DragEnd::Freed, &[]).unwrap();
    assert_eq!(scaled_by(&registry), windows[0], "its own");
    assert_eq!(others(&registry, &windows[0]), 0);
    assert_eq!(others(&registry, &windows[1]), 1);
    registry.apply(&moved(&windows[1], 9000)).unwrap();
    settle(&mut registry);
    assert_eq!(others(&registry, &windows[1]), 0);
}

#[test]
fn a_window_that_closes_leaves_its_group() {
    let (mut registry, windows) = row(5);
    registry.join(windows.clone());
    assert_eq!(others(&registry, &windows[0]), 4);
    let closed = HostEvent::Closed(windows[2].clone());
    registry.apply(&closed).unwrap();
    assert_eq!(others(&registry, &windows[0]), 3);
    settle(&mut registry);
    assert_eq!(others(&registry, &windows[0]), 1);
    assert_eq!(registry.arrangement().groups().len(), 2);
}

#[test]
fn a_layout_has_no_group_of_windows_that_never_open() {
    let (mut registry, mut windows) = row(1);
    let ids = SequentialIdGen::starting_at(50);
    let mut reserve = || registry.reserve(&app("chart"), &ids).unwrap();
    windows.extend([reserve(), reserve()]);
    let gone = InstanceId::generate(&ids);
    registry.join(windows.iter().cloned().chain([gone]));
    assert_eq!(others(&registry, &windows[0]), 2);
    // It is not parted before they have opened.
    settle(&mut registry);
    assert_eq!(others(&registry, &windows[0]), 2);
    let failed = HostEvent::OpenFailed {
        instance: windows[1].clone(),
        reason: HostError::Failed("no more".to_owned()),
    };
    registry.apply(&failed).unwrap();
    assert_eq!(others(&registry, &windows[0]), 1);
    registry.release(&windows[2]).unwrap();
    assert_eq!(others(&registry, &windows[0]), 0);
}

#[test]
fn a_hidden_window_belongs_with_no_other_until_it_shows() {
    let (mut registry, windows) = row(3);
    registry.join(windows.clone());
    registry.hide(&windows[2], true);
    assert_eq!(others(&registry, &windows[2]), 0);
    assert_eq!(others(&registry, &windows[0]), 1);
    let let_go = DragEnd::LetGo {
        shown: windows.clone(),
        scaled: windows[1].clone(),
    };
    registry.dragged(&windows[1], &let_go, &[]).unwrap();
    assert_eq!(others(&registry, &windows[1]), 1, "it is not in sight");
    registry.hide(&windows[2], false);
    registry.dragged(&windows[1], &let_go, &[]).unwrap();
    assert_eq!(others(&registry, &windows[1]), 2);

    registry.share(&windows, Some(&windows[0]));
    registry.hide(&windows[0], true);
    let tabs = registry.arrangement().tabs(&windows[1]).unwrap();
    assert_eq!((tabs.windows(), tabs.shown()), (&windows[1..], &windows[1]));
    // One that is not here changes nothing.
    let gone = InstanceId::generate(&SequentialIdGen::starting_at(50));
    registry.hide(&gone, true);
    assert!(!registry.is_hidden(&gone));
}

#[test]
fn a_minimised_window_stays_in_its_group() {
    let (mut registry, windows) = row(2);
    registry.join(windows.clone());
    let is_minimised =
        |registry: &WindowRegistry| registry.window(&windows[0]).unwrap().state.minimised;
    let report = HostEvent::Minimised(windows[0].clone());
    registry.apply(&report).unwrap();
    assert!(is_minimised(&registry));
    // The other goes elsewhere meanwhile.
    registry.apply(&moved(&windows[1], 9000)).unwrap();
    settle(&mut registry);
    assert_eq!(others(&registry, &windows[0]), 1);
    // It is back where it was.
    registry.apply(&moved(&windows[0], 0)).unwrap();
    assert!(!is_minimised(&registry));
    settle(&mut registry);
    assert_eq!(others(&registry, &windows[0]), 0);
}
