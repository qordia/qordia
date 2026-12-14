//! Slots: the screens of the desk that a module shows in place of the runtime's own.

use std::collections::BTreeSet;
use std::sync::Arc;

use qordia_core::InstanceId;
use qordia_permissions::Command;
use qordia_windows::fakes::Request;
use qordia_windows::{HostError, HostEvent};
use serde_json::{Value, json};

use crate::choosing::{
    desk_of, desk_with_modules, listed_of, registry_from, signed_in_with, window,
};
use crate::layouts::opened;
use crate::loading::{load_desk, machine_policy};
use crate::settings::toasts;
use crate::signing::{respond, sign_in, sign_out};
use crate::support::{Desk, desk_with, fixture_with, manifest_with_sign_in, no_fetch};

/// A module that shows the splash and the sign-in page.
pub(crate) fn brand() -> Value {
    json!({"id": "acme.brand", "version": "1.0.0", "engine": "*", "title": "Brand",
        "main": "index.js", "permissions": ["auth.signIn"], "window": {"width": 420, "height": 520},
        "contributes": {"slots": ["splash", "sign-in"]}})
}

/// A module that shows while the workspace has no app window open.
pub(crate) fn welcome() -> Value {
    json!({"id": "acme.welcome", "version": "1.0.0", "engine": "*", "title": "Welcome",
        "main": "index.js", "contributes": {"slots": ["empty-workspace"]}})
}

/// The windows of `app` that `requests` open.
fn opens(requests: &[Request], app: &str) -> Vec<InstanceId> {
    let opening = opened(requests).into_iter();
    let of_app = opening.filter(|spec| spec.app.as_str() == app);
    of_app.map(|spec| spec.instance.clone()).collect()
}

/// A sign-in desk with `modules`, started with nobody signed in: the brand's window, opening.
fn signed_out_with(modules: &[Value]) -> (Desk, InstanceId) {
    let desk = desk_with_modules(manifest_with_sign_in(), modules);
    desk.runtime.start();
    let requests = desk.host.take();
    assert!(
        !requests.contains(&Request::ShowSignIn(true)),
        "{requests:?}"
    );
    let [brand] = &opens(&requests, "acme.brand")[..] else {
        panic!("one window for the sign-in page: {requests:?}");
    };
    (desk, brand.clone())
}

/// A sign-in desk with `modules`, started with nobody signed in: the brand's window, opened.
pub(crate) fn signed_out_shown(modules: &[Value]) -> (Desk, InstanceId) {
    let (desk, brand) = signed_out_with(modules);
    desk.opened(&brand);
    let shown = [
        Request::Show(brand.clone(), true),
        Request::Focus(brand.clone()),
    ];
    assert_eq!(desk.host.take(), shown);
    (desk, brand)
}

fn current_module(desk: &Desk, page: &InstanceId) -> Value {
    desk.call_module(page, Command::CurrentModule, &json!({}))
        .ok()
}

#[test]
fn a_splash_module_shows_in_a_window_of_its_own_while_the_desk_starts() {
    let desk = desk_of(&[brand()]);
    desk.runtime.start();
    let requests = desk.host.take();
    let brand = opens(&requests, "acme.brand");
    assert_eq!(brand.len(), 1, "only for the splash: {requests:?}");
    assert_eq!(desk.host.splashes(), Vec::<bool>::new(), "not the theme's");
    desk.opened(&brand[0]);
    let shown = [
        Request::Show(brand[0].clone(), true),
        Request::Focus(brand[0].clone()),
    ];
    assert_eq!(desk.host.take(), shown);
    assert_eq!(current_module(&desk, &brand[0])["slot"], "splash");
    desk.opened(&opens(&requests, "blotter")[0]);
    assert_eq!(desk.host.take(), [Request::Close(brand[0].clone())]);
    assert_eq!(desk.host.splashes(), Vec::<bool>::new());
}

#[test]
fn the_runtimes_own_screen_shows_when_the_modules_window_does_not_open() {
    let desk = desk_of(&[brand()]);
    desk.host
        .refuse_with(HostError::Failed("no webview".to_owned()));
    desk.runtime.start();
    assert!(desk.host.splashes()[0], "the theme's");

    let (desk, window) = signed_out_with(&[brand()]);
    let reason = HostError::Failed("no webview".to_owned());
    let failed = HostEvent::OpenFailed {
        instance: window,
        reason,
    };
    desk.runtime.on_host_event(&failed).unwrap();
    assert_eq!(desk.host.take(), [Request::ShowSignIn(true)]);

    let (desk, window) = signed_out_shown(&[brand()]);
    desk.runtime
        .on_host_event(&HostEvent::Closed(window))
        .unwrap();
    assert_eq!(
        desk.host.take(),
        [Request::ShowSignIn(true)],
        "its page crashed"
    );
    // The runtime's page serves until the next session, so only one shows.
    desk.runtime.show_home();
    assert_eq!(desk.host.take(), [Request::RaiseSignIn]);
    sign_in(&desk);
    let requests = desk.host.take();
    assert!(
        requests.contains(&Request::ShowSignIn(false)),
        "{requests:?}"
    );
    desk.idle();
    let locked = desk.host.take();
    assert_eq!(
        opens(&locked, "acme.brand").len(),
        1,
        "a new session: {locked:?}"
    );
}

#[test]
fn a_workspace_left_empty_while_the_desk_is_locked_shows_its_module_once_unlocked() {
    let (desk, opened) = signed_in_with(&[welcome()]);
    let (blotter, chart) = (window(&opened, "blotter"), window(&opened, "chart"));
    let welcome = window(&opened, "acme.welcome");
    desk.idle();
    for app in [blotter, chart] {
        desk.runtime.on_host_event(&HostEvent::Closed(app)).unwrap();
    }
    let shown = Request::Show(welcome, true);
    assert!(!desk.host.take().contains(&shown), "not while locked");
    desk.come_back();
    let requests = desk.host.take();
    assert!(requests.contains(&shown), "{requests:?}");
}

#[test]
fn a_sign_in_module_signs_the_user_in_and_shows_again_once_they_sign_out() {
    let (desk, brand) = signed_out_shown(&[brand(), toasts()]);
    let page = current_module(&desk, &brand);
    assert_eq!(
        (page["slot"].clone(), page["permissions"].clone()),
        (json!("sign-in"), json!(["auth.signIn"]))
    );
    let session = desk
        .call_module(&brand, Command::GetSession, &json!({}))
        .ok();
    assert_eq!(session, "signedOut");
    assert!(
        desk.call_module(&brand, Command::GetStrings, &json!({}))
            .ok()
            .is_object()
    );
    desk.host.take();

    let signing_in = desk.call_module(&brand, Command::SignIn, &json!({}));
    for _ in 0..3 {
        respond(&desk);
    }
    assert!(signing_in.ok().is_null());
    let requests = desk.host.take();
    assert!(
        requests.contains(&Request::Close(brand.clone())),
        "{requests:?}"
    );
    assert!(
        !requests.contains(&Request::ShowSignIn(false)),
        "{requests:?}"
    );
    let toasts = opens(&requests, "acme.toasts");
    assert_eq!(opens(&requests, "acme.brand"), Vec::<InstanceId>::new());
    let (_, refused) = desk
        .call_module(&toasts[0], Command::SignIn, &json!({}))
        .error();
    assert!(refused.contains("auth.signIn"), "{refused}");

    let requests = sign_out(&desk);
    let again = opens(&requests, "acme.brand");
    assert_eq!(again.len(), 1, "{requests:?}");
    assert!(
        !requests.contains(&Request::ShowSignIn(true)),
        "{requests:?}"
    );
}

#[test]
fn a_slot_window_shows_when_the_desk_says_and_its_page_or_the_user_may_only_hide_it() {
    let (desk, brand) = signed_out_shown(&[brand()]);
    let show = json!({"shown": true, "focus": true});
    assert!(
        desk.call_module(&brand, Command::ShowWindow, &show)
            .ok()
            .is_null()
    );
    assert_eq!(desk.host.take(), Vec::<Request>::new());
    let close = HostEvent::CloseRequested(brand.clone());
    desk.runtime.on_host_event(&close).unwrap();
    assert_eq!(desk.host.take(), [Request::Show(brand.clone(), false)]);
    // A click on the tray icon, while nobody is signed in.
    desk.runtime.show_home();
    let shown = [Request::Show(brand.clone(), true), Request::Focus(brand)];
    assert_eq!(desk.host.take(), shown);
}

#[test]
fn a_desk_that_does_not_let_the_sign_in_module_sign_in_shows_the_runtimes_page() {
    let manifest = manifest_with_sign_in();
    let mut ceiled = listed_of(&brand());
    ceiled.entry.permissions = Some(BTreeSet::new());
    let registry = registry_from(&manifest, vec![ceiled]);
    let desk = desk_with(manifest, registry, Arc::default(), None);
    desk.runtime.start();
    let requests = desk.host.take();
    assert!(
        requests.contains(&Request::ShowSignIn(true)),
        "{requests:?}"
    );
    assert_eq!(opens(&requests, "acme.brand"), Vec::<InstanceId>::new());

    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("desk/modules/brand");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("qordia-module.json"), brand().to_string()).unwrap();
    let modules = json!([{"source": "./modules/brand"}]);
    let policies = machine_policy(json!({"AllowedModules": ["qordia.*"]}));
    let (registry, left_out) = load_desk(root.path(), &modules, &no_fetch(), false, &policies);
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    let desk = desk_with(manifest_with_sign_in(), registry, Arc::default(), None);
    desk.runtime.start();
    assert!(desk.host.take().contains(&Request::ShowSignIn(true)));
}

#[test]
fn the_empty_workspace_module_shows_while_no_app_window_is_open() {
    let manifest = fixture_with(|manifest| {
        let platform = manifest["platform"].as_object_mut().unwrap();
        platform.remove("startWorkspace");
    });
    let desk = desk_with_modules(manifest, &[welcome()]);
    desk.runtime.start();
    let welcome = opens(&desk.host.take(), "acme.welcome");
    desk.opened(&welcome[0]);
    assert_eq!(desk.host.take(), [Request::Show(welcome[0].clone(), true)]);
    let chart = desk.open("chart");
    let requests = desk.host.take();
    assert_eq!(requests[1..], [Request::Show(welcome[0].clone(), false)]);
    // The module shows its window itself; the desk leaves it while apps stay open.
    let show = json!({"shown": true});
    desk.call_module(&welcome[0], Command::ShowWindow, &show)
        .ok();
    desk.open("blotter");
    desk.host.take();
    desk.runtime
        .on_host_event(&HostEvent::Closed(chart))
        .unwrap();
    assert_eq!(
        desk.host.take(),
        Vec::<Request>::new(),
        "the blotter is open"
    );
}
