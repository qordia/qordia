//! Where the registry says that windows are, and go back to.

use super::*;

#[test]
fn a_maximised_window_keeps_the_place_it_goes_back_to() {
    let (mut registry, ids, instance) = with_chart();
    let own = |registry: &WindowRegistry| registry.window(&instance).unwrap().own;
    let maximised = placed(&instance, -8, Size::MAX, true);
    registry.apply(&maximised).unwrap();
    assert_eq!(own(&registry), (STATE.corner, STATE.size));
    let back = placed(&instance, 5, Size::MIN, false);
    registry.apply(&back).unwrap();
    let corner = Corner {
        x: 5,
        ..STATE.corner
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
    let same_place = HostEvent::Placed {
        instance: instance.clone(),
        corner: STATE.corner,
        size: STATE.size,
        maximised: false,
        aside: false,
        seen,
    };
    assert_eq!(registry.apply(&same_place), Ok(Change::Ignored));
    assert_eq!(registry.window(&instance).unwrap().state.seen, seen);
}
