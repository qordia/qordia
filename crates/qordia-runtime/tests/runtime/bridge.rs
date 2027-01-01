//! Programs on the desk's local bridge: they join the agent as instances of their apps of `type`
//! `other`, the agent's messages and the desk's events reach them through the bridge, and they call
//! only what a program without a window may.

use std::sync::Arc;

use qordia_core::{Classify, InstanceId, Limit};
use qordia_manifest::Manifest;
use qordia_permissions::Command;
use qordia_runtime::{Caller, Joining};
use qordia_types::ErrorCode;
use qordia_types::audit_event_v1::AuditType;
use serde_json::{Value, json};

use crate::support::{
    Desk, app, desk_for, fixture_with, manifest_signing_in, push_prices, sign_out, signed_in_on,
};
use crate::{choosing, roles};

/// The test desk with the prices program, where nobody signs in.
pub(crate) fn desk() -> Desk {
    let desk = desk_for(fixture_with(push_prices), Arc::default());
    desk.runtime.start();
    desk.serve();
    desk
}

/// How a program joins that says nothing of itself.
pub(crate) const AS_APP: Joining<'static> = Joining {
    instance: None,
    as_agent: false,
    chain: &Vec::new,
};

/// The prices program, joined.
pub(crate) fn joined(desk: &Desk) -> InstanceId {
    desk.runtime
        .bridge_join(&app("prices"), AS_APP, |_| {})
        .unwrap()
        .0
}

fn last_audit(desk: &Desk) -> (AuditType, Option<ErrorCode>, Option<String>) {
    let record = desk.audited.records().pop().unwrap();
    (record.type_, record.code, record.app.map(|app| app.id))
}

#[test]
fn a_program_joins_the_agent_and_hears_from_it_through_the_bridge() {
    let desk = desk();
    let (program, metadata) = desk
        .runtime
        .bridge_join(&app("prices"), AS_APP, |_| {})
        .unwrap();
    assert_eq!(metadata.app_id, "prices");
    assert_eq!(metadata.title.as_deref(), Some("Prices"));
    assert_eq!(metadata.instance_id.as_deref(), Some(program.as_str()));
    let ok = (AuditType::BridgeConnected, None, Some("prices".to_owned()));
    assert_eq!(last_audit(&desk), ok);
    desk.post(&program, "getInfoRequest", &json!({}));
    let sent = desk.bridge.sent.take();
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0].0, program.as_str());
    let info = &sent[0].1["payload"]["implementationMetadata"]["appMetadata"];
    assert_eq!(info["instanceId"], program.as_str());
    assert!(desk.sent.take().is_empty(), "nothing goes to the windows");
}

#[test]
fn a_window_and_a_program_share_a_channel() {
    let desk = desk();
    let blotter = desk.joined("blotter");
    let program = joined(&desk);
    for instance in [&blotter, &program] {
        desk.post(
            instance,
            "joinUserChannelRequest",
            &json!({ "channelId": "fdc3.channel.1" }),
        );
    }
    let listen = json!({ "channelId": "fdc3.channel.1", "contextType": null });
    desk.post(&program, "addContextListenerRequest", &listen);
    desk.sent.take();
    desk.bridge.sent.take();
    let context = json!({ "type": "fdc3.instrument", "id": { "ticker": "AAPL" } });
    let broadcast = json!({ "channelId": "fdc3.channel.1", "context": context });
    desk.post(&blotter, "broadcastRequest", &broadcast);
    let heard = desk.bridge.sent.take();
    let event = heard
        .iter()
        .find(|(_, m)| m["type"] == "broadcastEvent")
        .unwrap();
    assert_eq!(event.0, program.as_str());
    assert_eq!(event.1["payload"]["context"], context);
}

#[test]
fn only_a_program_of_the_desk_joins_and_each_refusal_is_recorded() {
    let desk = desk();
    for (id, code) in [
        ("blotter", ErrorCode::InvalidInput),
        ("nope", ErrorCode::NotFound),
    ] {
        let refused = desk
            .runtime
            .bridge_join(&app(id), AS_APP, |_| panic!("not attached"));
        assert_eq!(refused.unwrap_err().code(), code, "{id}");
        let (kind, audited, claimed) = last_audit(&desk);
        assert_eq!((kind, audited), (AuditType::BridgeRejected, Some(code)));
        assert_eq!(claimed.as_deref(), Some(id));
    }
    desk.runtime
        .bridge_refused(None, ErrorCode::Unauthenticated, "no such secret");
    let unknown = (
        AuditType::BridgeRejected,
        Some(ErrorCode::Unauthenticated),
        None,
    );
    assert_eq!(last_audit(&desk), unknown);
}

#[test]
fn at_most_the_cap_of_programs_join() {
    let desk = desk();
    for _ in 0..Limit::BridgeClients.max() {
        joined(&desk);
    }
    let refused = desk
        .runtime
        .bridge_join(&app("prices"), AS_APP, |_| {})
        .unwrap_err();
    assert_eq!(refused.code(), ErrorCode::LimitExceeded);
}

#[test]
fn a_program_that_left_is_gone_from_the_agent() {
    let desk = desk();
    let program = joined(&desk);
    desk.runtime.bridge_left(&program);
    let message = json!({ "type": "getInfoRequest", "meta": {}, "payload": {} }).to_string();
    let refused = desk.runtime.fdc3_post(&program, &message);
    assert!(refused.is_err(), "{refused:?}");
    let caller = Caller::Bridge(program);
    let gone = desk.call_as(&caller, Command::GetState, &json!({ "key": "k" }));
    assert_eq!(gone.error().0, ErrorCode::NotFound);
}

#[test]
fn a_program_calls_only_what_one_without_a_window_may() {
    let desk = desk();
    let program = Caller::Bridge(joined(&desk));
    let keep = json!({ "key": "last", "value": 1, "scope": "user" });
    desk.call_as(&program, Command::SetState, &keep).ok();
    let kept = desk.call_as(
        &program,
        Command::GetState,
        &json!({ "key": "last", "scope": "user" }),
    );
    assert_eq!(kept.ok(), json!(1));
    let (code, message) = desk
        .call_as(&program, Command::ListApps, &json!({}))
        .error();
    assert_eq!(code, ErrorCode::PermissionDenied);
    assert_eq!(
        message,
        "`list_apps` cannot be called over the local bridge"
    );
    let refused = (
        AuditType::PermissionDenied,
        Some(code),
        Some("prices".to_owned()),
    );
    assert_eq!(last_audit(&desk), refused);
}

#[test]
fn a_program_hears_of_the_state_it_may_use_once_it_watches() {
    let desk = desk();
    let program = joined(&desk);
    let dock = desk.open("dock");
    desk.events.take();
    let keep = json!({ "key": "last", "value": 1, "scope": "user" });
    desk.call(&dock, Command::SetState, &keep).ok();
    assert!(desk.bridge.events.take().is_empty(), "not yet watching");
    let watch = desk.call_as(
        &Caller::Bridge(program.clone()),
        Command::WatchEvents,
        &json!({}),
    );
    assert_eq!(watch.ok(), Value::Null);
    let window = desk.call(&dock, Command::WatchEvents, &json!({}));
    assert_eq!(
        window.error().0,
        ErrorCode::InvalidInput,
        "a page watches through its own channel"
    );
    let keep = json!({ "key": "last", "value": 2, "scope": "user" });
    desk.call(&dock, Command::SetState, &keep).ok();
    let heard = desk.bridge.events.take();
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert_eq!(heard[0].0["type"], "state.changed");
    assert_eq!(heard[0].1, core::slice::from_ref(&program));
    let pages = desk.events.take();
    assert!(
        pages
            .iter()
            .all(|(_, audience)| !audience.contains(&program))
    );
}

/// The desk where users sign in, with the prices program.
fn signing_in() -> Manifest {
    manifest_signing_in(push_prices)
}

#[test]
fn a_program_joins_only_while_someone_is_signed_in_and_is_gone_as_they_sign_out() {
    let desk = desk_for(signing_in(), Arc::default());
    desk.runtime.start();
    let early = desk
        .runtime
        .bridge_join(&app("prices"), AS_APP, |_| {})
        .unwrap_err();
    assert_eq!(early.code(), ErrorCode::Unauthenticated);
    signed_in_on(&desk);
    let program = joined(&desk);
    sign_out(&desk);
    let ended = desk.bridge.take_ended();
    assert_eq!(ended.len(), 1, "{ended:?}");
    assert_eq!(ended[0].0, program);
    assert_eq!(ended[0].1.code, ErrorCode::Unauthenticated);
    // Gone before its connection has ended: it neither posts nor calls, for whoever comes next.
    signed_in_on(&desk);
    let message = json!({ "type": "getInfoRequest", "meta": {}, "payload": {} }).to_string();
    assert!(desk.runtime.bridge_post(&program, &message).is_err());
    let caller = Caller::Bridge(program.clone());
    let refused = desk.call_as(&caller, Command::GetUser, &json!({}));
    assert_eq!(refused.error().0, ErrorCode::NotFound);
    desk.runtime.bridge_left(&program);
    assert_eq!(desk.bridge.take_ended(), [], "ended once");
}

#[test]
fn a_running_program_is_offered_and_picked_as_one_and_not_as_a_new_window() {
    let manifest = fixture_with(push_prices);
    let desk = choosing::desk_with_modules(manifest, &[choosing::resolver("acme.resolver")]);
    let (desk, opened) = choosing::start(desk);
    let resolver = choosing::window(&opened, "acme.resolver");
    choosing::listen(&desk, &resolver, true).ok();
    let blotter = choosing::window(&opened, "blotter");
    let programs = [joined(&desk), joined(&desk)];
    let offered = programs
        .iter()
        .map(|p| json!({ "appId": "prices", "instanceId": p.as_str() }));
    let offered: Vec<_> = offered.chain([json!({ "appId": "prices" })]).collect();
    let options = json!([{ "intent": { "name": "GetPrice" }, "apps": offered }]);
    let raised = desk.call(
        &blotter,
        Command::Fdc3ChooseIntent,
        &json!({ "appIntents": options }),
    );
    let (asked, _) = choosing::heard(&desk).pop().unwrap();
    let choices = asked["choices"].as_array().unwrap();
    assert_eq!(
        choices.len(),
        2,
        "no new instance of a program: {choices:?}"
    );
    for (choice, (program, ordinal)) in choices.iter().zip(programs.iter().zip(1..)) {
        let expected = json!({ "instanceId": program.as_str(), "ordinal": ordinal });
        assert_eq!(choice["program"], expected);
        assert_eq!(choice.get("window"), None);
    }
    let id = asked["id"].as_u64().unwrap();
    choosing::answer(&desk, &resolver, id, Some(1));
    let second = json!({ "appId": "prices", "instanceId": programs[1].as_str() });
    assert_eq!(
        raised.ok(),
        json!({ "intent": "GetPrice", "appId": second })
    );
}

#[test]
fn a_program_leaves_once_its_user_loses_its_app() {
    let manifest = manifest_signing_in(|manifest| {
        push_prices(manifest);
        manifest["auth"]["roles"] = json!({ "grants": { "trader": ["g1"] } });
        manifest["apps"][4]["roles"] = json!(["trader"]);
    });
    let desk = desk_for(manifest, Arc::default());
    desk.idp.set_claim("groups", json!(["g1"]));
    signed_in_on(&desk);
    let program = joined(&desk);
    roles::moved_to(&desk, &["g1", "g2"]);
    assert_eq!(desk.bridge.take_ended(), [], "it still has the app");
    roles::moved_to(&desk, &[]);
    let ended = desk.bridge.take_ended();
    assert_eq!(ended.len(), 1, "{ended:?}");
    assert_eq!(
        (&ended[0].0, ended[0].1.code),
        (&program, ErrorCode::NotFound)
    );
    let refused = desk
        .runtime
        .bridge_join(&app("prices"), AS_APP, |_| {})
        .unwrap_err();
    assert_eq!(refused.code(), ErrorCode::NotFound);
}
