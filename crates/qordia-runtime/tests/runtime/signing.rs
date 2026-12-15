//! Signing the user in, as the sign-in page and the provider do.

use std::sync::Arc;
use std::time::Duration;

use qordia_auth::fakes::reports;
use qordia_manifest::Manifest;
use qordia_permissions::Command;
use qordia_runtime::Caller;
use qordia_windows::WindowSpec;
use qordia_windows::fakes::Request;
use serde_json::{Value, json};

use crate::support::{Answered, Desk, desk_for, fixture_with};

/// The sign-in page calls `command`.
pub(crate) fn sign_in_page(desk: &Desk, command: Command) -> Answered {
    desk.call_as(&Caller::SignIn, command, &json!({}))
}

/// The provider and the browser do once what they were asked.
pub(crate) fn respond(desk: &Desk) {
    let auth = desk.runtime.manifest().auth().unwrap();
    let now = desk.clock.advance(Duration::ZERO);
    for report in reports(auth, desk.user.get(), &desk.idp, &desk.browser, now) {
        desk.runtime.on_auth_report(report);
    }
}

/// Signs the user in, and returns the answer the sign-in page got.
pub(crate) fn sign_in(desk: &Desk) -> Answered {
    let answer = sign_in_page(desk, Command::SignIn);
    // The sign-in page's address, the page itself, and the code.
    for _ in 0..3 {
        respond(desk);
    }
    answer
}

/// A desk where alice has signed in, with her start workspace open.
pub(crate) fn signed_in() -> Desk {
    let desk = desk_with_sign_in();
    signed_in_on(&desk);
    desk
}

/// Starts `desk` and signs alice in, then opens every window it asks for. Returns those.
pub(crate) fn signed_in_on(desk: &Desk) -> Vec<WindowSpec> {
    desk.runtime.start();
    sign_in(desk);
    let opened = open_asked(desk);
    desk.events.take();
    opened
}

/// Opens every window `desk` asks for, as the host does. Returns those.
pub(crate) fn open_asked(desk: &Desk) -> Vec<WindowSpec> {
    let mut opened = Vec::new();
    for request in desk.host.take() {
        if let Request::Open(spec) = request {
            desk.opened(&spec.instance);
            opened.push(*spec);
        }
    }
    opened
}

/// The sign-in page signs the user out, and the desk puts their windows away: what it asked of
/// the host meanwhile.
pub(crate) fn sign_out(desk: &Desk) -> Vec<Request> {
    sign_in_page(desk, Command::SignOut);
    desk.wait(Duration::from_secs(1));
    desk.serve()
}

/// Where users sign in.
pub(crate) const ISSUER: &str = "https://login.acme.example";

/// The same desk, where users sign in and the chart may use the scope `trades`.
pub(crate) fn desk_with_sign_in() -> Desk {
    desk_for(manifest_with_sign_in(), Arc::default())
}

/// The `auth` of a desk where users sign in with the fake provider, and which locks after 15 idle
/// minutes.
pub(crate) fn sign_in_settings() -> Value {
    json!({
        "issuer": ISSUER, "clientId": "desk", "scopes": ["trades", "documents"],
        "session": { "idleMinutes": 15 },
    })
}

/// The manifest of [`desk_with_sign_in`], which names a state service too.
pub(crate) fn manifest_with_sign_in() -> Manifest {
    manifest_signing_in(|_| {})
}

/// The same, as `edit` changes it.
pub(crate) fn manifest_signing_in(edit: impl FnOnce(&mut Value)) -> Manifest {
    fixture_with(|manifest| {
        manifest["auth"] = sign_in_settings();
        manifest["apps"][1]["auth"] = json!({ "scopes": ["openid", "trades"] });
        manifest["state"]["remote"] = json!({
            "url": "https://state.acme.example", "scopes": ["documents"],
        });
        edit(manifest);
    })
}

/// The entry of the secret store where `desk` keeps the session of its fake provider.
pub(crate) fn session_entry(desk: &Desk) -> String {
    format!("{} {ISSUER} desk", desk.runtime.manifest().desk_id())
}
