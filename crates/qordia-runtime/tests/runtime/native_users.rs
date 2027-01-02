//! Native apps as their user signs out and comes back, or another user signs in.

use core::time::Duration;

use qordia_core::InstanceId;
use qordia_runtime::fakes::AskedNative;
use qordia_runtime::{Became, RuntimeError, TICK};
use serde_json::json;

use crate::agents::{instrument, join_red, sent_to};
use crate::layouts::CHANNEL;
use crate::native_fdc3::{self, as_started, join, raise};
use crate::natives::{
    RISK, becomes, begun, has_run, open, push_natives, signed_in, signed_in_to, started,
};
use crate::support::{Desk, app, sign_in, sign_out};

/// Signs alice out, and bob in.
fn bob_follows(desk: &Desk) {
    desk.host.take();
    sign_out(desk);
    desk.user.set("bob");
    sign_in(desk);
    desk.processes.asked();
}

#[test]
fn signing_out_closes_what_closes_with_the_desk_unless_the_user_is_back() {
    let (desk, chart) = signed_in();
    let sheet = started(&desk, &chart, "sheet");
    sign_out(&desk);
    let closes = AskedNative::Close(sheet, true);
    assert!(desk.processes.asked().contains(&closes));
    sign_in(&desk);
    desk.wait(Duration::from_secs(10));
    assert_eq!(
        desk.processes.asked(),
        [],
        "alice is back, and so is her app"
    );
    sign_out(&desk);
    let asked = desk.processes.asked();
    assert!(asked.contains(&closes), "its windows are asked again");
}

/// A desk that bob has signed in to after alice, with her `sheet`, which still closes. One runs at a time.
fn left_to_bob() -> (Desk, InstanceId) {
    let (desk, chart) = signed_in_to(|manifest| {
        push_natives(manifest);
        has_run(manifest, "sheet", "instances", json!("one"));
    });
    let alices = started(&desk, &chart, "sheet");
    assert_eq!(
        open(&desk, &chart, "sheet").ok()["instanceId"],
        alices.as_str()
    );
    bob_follows(&desk);
    (desk, alices)
}

#[test]
fn an_app_that_closes_as_its_user_left_is_not_the_next_users() {
    let (desk, alices) = left_to_bob();
    let chart = desk.open("chart");
    assert_ne!(started(&desk, &chart, "sheet"), alices);
}

#[test]
fn the_agent_starts_the_next_users_own_while_the_last_users_closes() {
    let (desk, alices) = left_to_bob();
    let blotter = desk.joined("blotter");
    let open = json!({ "app": { "appId": "sheet" } });
    desk.post(&blotter, "openRequest", &open);
    let bobs = begun(&desk);
    assert_ne!(bobs, alices);
    becomes(&desk, &bobs, Became::Started(RISK.to_owned()));
    desk.processes.asked();
    desk.post(&blotter, "openRequest", &open);
    assert_eq!(desk.processes.asked(), [], "bob's own is the one that runs");
}

#[test]
fn a_program_joins_only_for_the_user_that_the_desk_started_it_for() {
    let (desk, chart) = signed_in_to(native_fdc3::push_natives);
    let risk = started(&desk, &chart, "risk");
    join(&desk, "risk", &risk);
    bob_follows(&desk);
    let refused = desk
        .runtime
        .bridge_join(&app("risk"), as_started(&risk), |_| {});
    assert_eq!(refused, Err(RuntimeError::AnotherUser(app("risk"))));
}

/// A desk that alice has signed in to, whose `risk` speaks FDC3 and closes with the desk. One runs at a time.
fn closing_risk() -> Desk {
    let (desk, _) = signed_in_to(|manifest| {
        native_fdc3::push_natives(manifest);
        has_run(manifest, "risk", "closeWithDesk", json!(true));
    });
    desk.processes.open();
    desk
}

/// An intent starts `risk`.
fn raised(desk: &Desk) -> InstanceId {
    let blotter = desk.joined("blotter");
    raise(desk, &blotter, "ViewRisk", "risk", &instrument());
    let risk = begun(desk);
    becomes(desk, &risk, Became::Started(RISK.to_owned()));
    risk
}

#[test]
fn the_next_users_intent_does_not_go_to_a_program_that_closes_as_its_user_left() {
    for joined in [false, true] {
        let desk = closing_risk();
        let alices = raised(&desk);
        if joined {
            join(&desk, "risk", &alices);
        }
        bob_follows(&desk);
        assert_ne!(raised(&desk), alices, "joined: {joined}");
    }
}

#[test]
fn a_program_that_still_closes_as_its_user_is_back_joins_again_on_its_channel() {
    let desk = closing_risk();
    let risk = raised(&desk);
    join(&desk, "risk", &risk);
    join_red(&desk, &risk);
    desk.host.take();
    sign_out(&desk);
    desk.wait(TICK);
    desk.runtime.bridge_left(&risk);
    sign_in(&desk);
    join(&desk, "risk", &risk);
    sent_to(&desk, &risk);
    desk.post(&risk, "getCurrentChannelRequest", &json!({}));
    let told = sent_to(&desk, &risk).pop().unwrap();
    assert_eq!(told["channel"]["id"], CHANNEL);
}
