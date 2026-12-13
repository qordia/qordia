//! The splash: shown while the desk starts, until it has something else to show.

use std::sync::Arc;

use core::time::Duration;
use qordia_windows::{HostError, HostEvent};
use serde_json::json;

use crate::layouts::opened;
use crate::support::{ISSUER, desk, desk_for, fixture_with, signed_in_on};

#[test]
fn the_splash_shows_until_a_window_of_the_first_layout_opens_and_only_once_a_run() {
    let desk = desk();
    desk.runtime.start();
    assert_eq!(
        desk.host.splashes(),
        [true],
        "while the start workspace opens"
    );
    let requests = desk.host.take();
    let opening = opened(&requests);
    desk.opened(&opening[0].instance);
    assert_eq!(desk.host.splashes(), [false], "the other is still opening");
    desk.runtime.on_second_start(&[]);
    desk.wait(Duration::from_secs(10));
    assert_eq!(desk.host.splashes(), Vec::<bool>::new());
}

#[test]
fn the_splash_closes_once_no_window_of_the_first_layout_is_still_opening() {
    let desk = desk();
    desk.runtime.start();
    let requests = desk.host.take();
    let opening = opened(&requests);
    assert_eq!(opening.len(), 2, "both apps of the start workspace");
    let mut seen = Vec::new();
    for spec in opening {
        let instance = spec.instance.clone();
        let reason = HostError::Failed("no webview".to_owned());
        let failed = HostEvent::OpenFailed { instance, reason };
        desk.runtime.on_host_event(&failed).unwrap();
        seen.push(desk.host.splashes());
    }
    assert_eq!(
        seen,
        [vec![true], vec![false]],
        "the other was still opening"
    );
}

#[test]
fn the_splash_closes_when_the_first_layout_opens_no_window() {
    let manifest = fixture_with(|manifest| {
        manifest["platform"]
            .as_object_mut()
            .unwrap()
            .remove("startWorkspace");
    });
    let desk = desk_for(manifest, Arc::default());
    desk.runtime.start();
    assert_eq!(desk.host.splashes(), [true, false]);
}

#[test]
fn the_splash_shows_ten_seconds_at_most() {
    let desk = desk();
    desk.runtime.start();
    desk.host.take();
    desk.wait(Duration::from_secs(9));
    assert_eq!(desk.host.splashes(), [true], "its windows have not opened");
    desk.wait(Duration::from_secs(1));
    assert_eq!(desk.host.splashes(), [false]);
}

#[test]
fn the_splash_closes_when_sign_in_shows_and_never_shows_before_it() {
    // A desk that keeps its session for the next start, as one that never locks does.
    let auth = json!({"issuer": ISSUER, "clientId": "desk", "scopes": ["trades"]});
    let manifest = || fixture_with(|manifest| manifest["auth"] = auth.clone());
    let desk = desk_for(manifest(), Arc::default());
    signed_in_on(&desk);
    assert_eq!(
        desk.host.splashes(),
        Vec::<bool>::new(),
        "sign-in showed at once"
    );

    let next = desk.again_on(manifest());
    assert_eq!(next.host.splashes(), [true]);
    next.runtime.sign_out();
    assert_eq!(next.host.splashes(), [false]);
}
