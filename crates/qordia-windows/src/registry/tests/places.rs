//! Where the registry says that windows are, and go back to.

use super::*;

#[test]
fn a_maximised_window_keeps_the_place_it_goes_back_to() {
    let (mut registry, ids, instance) = with_chart();
    let own = |registry: &WindowRegistry| registry.window(&instance).unwrap().own;
    let resized = |maximised| HostEvent::Resized {
        instance: instance.clone(),
        size: if maximised { Size::MAX } else { Size::MIN },
        maximised,
        seen: STATE.seen,
    };
    registry.apply(&resized(true)).unwrap();
    registry.apply(&moved(&instance, -8)).unwrap();
    assert_eq!(own(&registry), (STATE.corner, STATE.size));
    registry.apply(&resized(false)).unwrap();
    registry.apply(&moved(&instance, 5)).unwrap();
    let corner = Corner {
        x: 5,
        y: 0,
        dpi: 96,
    };
    assert_eq!(own(&registry), (corner, Size::MIN));

    // One that opens maximised has never been at its own place.
    let instance = registry.reserve(&app("chart"), &ids).unwrap();
    registry.opens_at(&instance, (corner, Size::MIN));
    let maximised = WindowState {
        maximised: true,
        ..STATE
    };
    let report = HostEvent::Opened {
        instance: instance.clone(),
        state: maximised,
    };
    registry.apply(&report).unwrap();
    let window = registry.window(&instance).unwrap();
    assert_eq!((window.state, window.own), (maximised, (corner, Size::MIN)));
}

#[test]
fn what_the_user_sees_of_a_window_changes_without_news_for_apps() {
    let (mut registry, _, instance) = with_chart();
    let seen = Area {
        width: 1010,
        ..STATE.seen
    };
    let same_place = HostEvent::Moved {
        instance: instance.clone(),
        corner: STATE.corner,
        seen,
    };
    assert_eq!(registry.apply(&same_place), Ok(Change::Ignored));
    assert_eq!(registry.window(&instance).unwrap().state.seen, seen);
}
