//! A user's settings, and what modules keep for them, on their other computers: each comes with
//! them, unless it stays on the computer it was set on.

use qordia_core::InstanceId;
use qordia_permissions::Command;
use serde_json::{Value, json};

use crate::modules::module_window;
use crate::service::Service;
use crate::settings::{changed, get, set, toasts};
use crate::support::Desk;
use crate::sync::{computer_with, sync};

/// A computer of alice's with `module`, whose window is open, once it has synced.
pub(crate) fn with(service: &Service, module: Value) -> (Desk, InstanceId) {
    let desk = computer_with(service, &[module]);
    let window = module_window(&desk).instance;
    sync(&desk).unwrap();
    desk.events.take();
    (desk, window)
}

#[test]
fn a_module_hears_of_its_setting_from_another_computer() {
    let service = Service::default();
    let ((home, there), (office, here)) = (with(&service, toasts()), with(&service, toasts()));
    set(&home, &there, "seconds", &json!(8)).ok();
    sync(&home).unwrap();
    sync(&office).unwrap();
    assert_eq!(office.events.take(), [(changed(8), vec![here])]);
}

#[test]
fn a_users_value_of_a_setting_of_this_computer_stays_on_it() {
    let service = Service::default();
    let ((home, there), (office, here)) = (with(&service, toasts()), with(&service, toasts()));
    set(&home, &there, "place", &json!("top")).ok();
    sync(&home).unwrap();
    sync(&office).unwrap();
    assert!(
        office.events.take().is_empty(),
        "nothing came to the office"
    );
    assert_eq!(get(&home, &there, "place").ok(), "top");
    assert_eq!(get(&office, &here, "place").ok(), "corner");
}

#[test]
fn a_value_that_roams_is_not_heard_where_the_setting_stays_on_the_computer() {
    let service = Service::default();
    let mut roaming = toasts();
    let place = &mut roaming["contributes"]["settings"]["place"];
    place.as_object_mut().unwrap().remove("scope");
    let ((older, there), (home, here)) = (with(&service, roaming), with(&service, toasts()));
    set(&older, &there, "place", &json!("top")).ok();
    sync(&older).unwrap();
    sync(&home).unwrap();
    assert!(home.events.take().is_empty(), "not the user's value here");
    assert_eq!(get(&home, &here, "place").ok(), "corner");
}

#[test]
fn a_module_hears_of_its_state_from_another_computer_but_not_of_what_is_sensitive() {
    let service = Service::default();
    let ((home, there), (office, here)) = (with(&service, toasts()), with(&service, toasts()));
    let seen = json!({ "key": "seen", "value": ["a"] });
    home.call_module(&there, Command::SetState, &seen).ok();
    let place = json!({ "key": "place", "value": { "x": 0.5 }, "sensitive": true });
    home.call_module(&there, Command::SetState, &place).ok();
    sync(&home).unwrap();
    sync(&office).unwrap();
    let event = json!({ "type": "state.changed", "scope": "app", "key": "seen", "value": ["a"] });
    assert_eq!(office.events.take(), [(event, vec![here.clone()])]);
    let read = |desk: &Desk, from, key| {
        let key = json!({ "key": key });
        desk.call_module(from, Command::GetState, &key).ok()
    };
    assert_eq!(read(&office, &here, "seen"), json!(["a"]));
    assert_eq!(read(&home, &there, "place"), json!({ "x": 0.5 }));
    assert_eq!(read(&office, &here, "place"), Value::Null);
}
