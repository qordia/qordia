//! `list_tools` and `call_tool`, which an agent uses in place of `window.fdc3`.

use std::time::Duration;

use qordia_core::{InstanceId, Limit};
use qordia_permissions::Command;
use qordia_runtime::Caller;
use qordia_types::ErrorCode;
use qordia_types::audit_event_v1::{ApprovalAnswer, AuditType};
use serde_json::{Value, json};

use crate::agents::{
    broadcast, desk, desk_with, instrument, join_red, listed, records, sent_to, uses,
};
use crate::approvals;
use crate::bridge::joined as join_bridge;
use crate::support::{Answered, Desk};

/// Has `agent` call `tool` with `input`.
pub(crate) fn call(desk: &Desk, agent: &InstanceId, tool: &str, input: &Value) -> Answered {
    let args = json!({ "name": tool, "input": input });
    desk.call(agent, Command::CallTool, &args)
}

/// Has `agent` ask for the limits of an instrument.
fn ask_limits(desk: &Desk, agent: &InstanceId) -> Answered {
    call(
        desk,
        agent,
        "risk__GetLimits",
        &json!({ "context": instrument() }),
    )
}

/// The risk app, which listens for `GetLimits`.
fn risk(desk: &Desk) -> InstanceId {
    let risk = desk.joined("risk");
    let listen = json!({ "intent": "GetLimits" });
    desk.post(&risk, "addIntentListenerRequest", &listen);
    sent_to(desk, &risk);
    risk
}

/// Has `risk` answer the intent it was last given with `result`.
fn answer(desk: &Desk, risk: &InstanceId, result: &Value) {
    let events = desk.sent.take();
    let (_, event) = events
        .iter()
        .rfind(|(_, m)| m["type"] == "intentEvent")
        .unwrap();
    let payload = json!({
        "intentEventUuid": event["meta"]["eventUuid"],
        "raiseIntentRequestUuid": event["payload"]["raiseIntentRequestUuid"],
        "intentResult": result,
    });
    desk.post(risk, "intentResultRequest", &payload);
}

#[test]
fn only_an_agent_has_tools() {
    let desk = desk();
    let agent = Caller::Bridge(join_bridge(&desk));
    let tools = desk.call_as(&agent, Command::ListTools, &json!({})).ok();
    let names: Vec<_> = tools
        .as_array()
        .unwrap()
        .iter()
        .map(|t| &t["name"])
        .collect();
    assert_eq!(
        names,
        [
            "find_apps",
            "get_context",
            "list_windows",
            "risk__GetLimits"
        ]
    );
    let blotter = desk.open("blotter");
    for command in [Command::ListTools, Command::CallTool] {
        let (code, message) = desk
            .call(&blotter, command, &json!({ "name": "find_apps" }))
            .error();
        assert_eq!(code, ErrorCode::PermissionDenied);
        assert!(message.contains("is for agents"), "{message}");
    }
    assert!(uses(&desk).is_empty(), "listing tools uses none");
}

#[test]
fn an_agent_finds_apps_and_windows() {
    let desk = desk();
    let agent = desk.joined("assistant");
    let _risk = risk(&desk);
    let all = call(&desk, &agent, "find_apps", &json!({})).ok();
    assert_eq!(all["apps"].as_array().unwrap().len(), 7);
    let wanted = json!({ "intent": "GetLimits", "contextType": "fdc3.instrument" });
    let found = call(&desk, &agent, "find_apps", &wanted).ok();
    let risk = json!([{ "appId": "risk", "title": "Risk", "running": true,
        "description": "Limits by instrument.", "intents": ["GetLimits"] }]);
    assert_eq!(found, json!({ "apps": risk }));
    let other = json!({ "intent": "ViewChart", "contextType": "fdc3.order" });
    let none = call(&desk, &agent, "find_apps", &other).ok();
    assert_eq!(none, json!({ "apps": [] }));
    let windows = call(&desk, &agent, "list_windows", &json!({})).ok();
    let as_command = desk.call(&agent, Command::ListWindows, &json!({})).ok();
    assert_eq!(windows, json!({ "windows": as_command }));
    let (code, _) = call(&desk, &agent, "find_apps", &json!({ "app": "risk" })).error();
    assert_eq!(code, ErrorCode::InvalidInput);
    let used = uses(&desk);
    assert_eq!(used.len(), 6, "{used:?}");
    assert_eq!(
        used[5],
        ("find_apps".to_owned(), Some(ErrorCode::InvalidInput))
    );
}

#[test]
fn an_agent_finds_the_apps_that_take_a_context_from_a_channel_or_with_an_intent() {
    let desk = desk();
    let agent = desk.joined("assistant");
    let taking = |wanted: Value| {
        let found = call(&desk, &agent, "find_apps", &wanted).ok();
        let apps = found["apps"].as_array().unwrap().iter();
        let ids = apps.map(|app| app["appId"].as_str().unwrap().to_owned());
        ids.collect::<Vec<_>>()
    };
    let instrument = taking(json!({ "contextType": "fdc3.instrument" }));
    for app in ["assistant", "prices", "risk"] {
        assert!(instrument.contains(&app.to_owned()), "{instrument:?}");
    }
    let order = taking(json!({ "contextType": "fdc3.order" }));
    assert_eq!(order, ["assistant", "prices"], "from an app channel");
    let raised = taking(json!({ "intent": "GetLimits", "contextType": "fdc3.order" }));
    assert!(raised.is_empty(), "not with that intent: {raised:?}");
}

#[test]
fn an_intents_tool_answers_with_its_result() {
    let desk = desk();
    let agent = desk.joined("assistant");
    let refused = ask_limits(&desk, &agent).error();
    assert_eq!(
        refused.0,
        ErrorCode::Unavailable,
        "risk does not run: {refused:?}"
    );
    let risk = risk(&desk);
    let order = json!({ "context": { "type": "fdc3.order" } });
    let (code, message) = call(&desk, &agent, "risk__GetLimits", &order).error();
    assert_eq!(code, ErrorCode::InvalidInput);
    assert!(message.contains("`fdc3.instrument`"), "{message}");

    sent_to(&desk, &agent);
    let asked = ask_limits(&desk, &agent);
    assert!(asked.is_waiting());
    let limits = json!({ "type": "acme.limits", "most": 5 });
    answer(&desk, &risk, &json!({ "context": limits }));
    let answered = asked.ok();
    assert_eq!(answered["context"], limits);
    assert_eq!(answered["metadata"]["source"]["appId"], "risk");
    assert!(
        sent_to(&desk, &agent).is_empty(),
        "its page did not raise it"
    );

    let nothing = ask_limits(&desk, &agent);
    answer(&desk, &risk, &json!({}));
    assert_eq!(nothing.ok(), json!({ "context": null, "metadata": null }));
    let channel = ask_limits(&desk, &agent);
    let red = json!({ "channel": { "id": "fdc3.channel.1", "type": "user" } });
    answer(&desk, &risk, &red);
    assert_eq!(channel.error().0, ErrorCode::Unavailable);
    let codes: Vec<_> = uses(&desk).into_iter().map(|(_, code)| code).collect();
    let (gone, wrong) = (ErrorCode::Unavailable, ErrorCode::InvalidInput);
    assert_eq!(codes, [Some(gone), Some(wrong), None, None, Some(gone)]);
}

#[test]
fn a_tool_that_only_does_something_answers_null() {
    let desk = approvals::desk();
    let agent = desk.joined("assistant");
    let blotter = desk.open("blotter");
    desk.host.take();
    let focus = json!({ "instanceId": blotter.as_str(), "action": "focus" });
    for (tool, input) in [
        ("notify", json!({ "title": "Hi", "body": "There" })),
        (
            "share_context",
            json!({ "channelId": "fdc3.channel.1", "context": instrument() }),
        ),
        ("arrange_windows", focus),
        ("save_workspace", json!({ "name": "mine" })),
    ] {
        let asked = call(&desk, &agent, tool, &input);
        approvals::answer(&desk, ApprovalAnswer::AllowedOnce);
        desk.serve();
        desk.wait(Duration::from_secs(1));
        assert_eq!(asked.ok(), Value::Null, "{tool}");
    }
}

#[test]
fn an_agent_has_only_so_many_intents_waiting() {
    let desk = desk();
    let agent = desk.joined("assistant");
    let _risk = risk(&desk);
    let most = Limit::AgentIntentsWaiting.max();
    let waiting: Vec<_> = (0..most).map(|_| ask_limits(&desk, &agent)).collect();
    assert!(waiting.iter().all(Answered::is_waiting));
    let refused = ask_limits(&desk, &agent).refusal();
    assert_eq!(refused.code, ErrorCode::LimitExceeded);
    assert_eq!(refused.details["reason"], "tooManyWaiting");
    call(&desk, &agent, "find_apps", &json!({})).ok();
    // Its page loads again, so nothing hears the answers.
    desk.runtime.fdc3_connect(&agent, || {}).unwrap();
    for ended in waiting {
        assert_eq!(ended.error().0, ErrorCode::Unavailable);
    }
    assert!(ask_limits(&desk, &agent).is_waiting());
    assert_eq!(records(&desk, AuditType::AgentCalled).len(), most + 2);
}

#[test]
fn an_agent_needs_a_channel_and_a_page_on_the_desk_to_read_a_context() {
    let desk = desk();
    let agent = desk.open("assistant");
    let get = |input: Value| call(&desk, &agent, "get_context", &input);
    let (code, message) = get(json!({})).error();
    assert_eq!(code, ErrorCode::InvalidInput);
    assert!(message.contains("`channelId`"), "{message}");
    let red = json!({ "channelId": "fdc3.channel.1" });
    let (_, message) = get(red.clone()).error();
    assert!(message.contains("not connected"), "{message}");
    desk.runtime.fdc3_connect(&agent, || {}).unwrap();
    let blotter = desk.joined("blotter");
    broadcast(&desk, &blotter, "fdc3.channel.1", &instrument());
    assert_eq!(get(red).ok()["context"], instrument());
    join_red(&desk, &agent);
    assert_eq!(get(json!({})).ok()["context"], instrument());
}

#[test]
fn a_record_never_holds_what_an_agent_gave_a_tool() {
    let desk = desk();
    let agent = desk.joined("assistant");
    let _risk = risk(&desk);
    for input in [
        json!({ "context": "SECRET" }),
        json!({ "SECRET": 1 }),
        json!({ "context": { "type": "SECRET" } }),
    ] {
        let (code, message) = call(&desk, &agent, "risk__GetLimits", &input).error();
        assert_eq!(code, ErrorCode::InvalidInput);
        assert!(message.contains("SECRET"), "the agent hears why: {message}");
    }
    let records = serde_json::to_string(&records(&desk, AuditType::AgentCalled)).unwrap();
    assert!(!records.contains("SECRET"), "{records}");
}

#[test]
fn another_request_with_its_uuid_does_not_end_a_raise() {
    let desk = desk();
    let agent = desk.joined("assistant");
    let risk = risk(&desk);
    let post = |kind: &str, payload: Value| {
        let meta = json!({ "requestUuid": "u1", "timestamp": "2026-12-02T11:30:00.000Z" });
        let message = json!({ "type": kind, "meta": meta, "payload": payload });
        desk.runtime
            .fdc3_post(&agent, &message.to_string())
            .unwrap();
    };
    let raise = |to: Value| json!({ "intent": "GetLimits", "context": instrument(), "app": to });
    let running = json!({ "appId": "risk", "instanceId": risk.as_str() });
    post("raiseIntentRequest", raise(running));
    assert!(uses(&desk).is_empty(), "it waits for the result");
    post("getInfoRequest", json!({}));
    post("raiseIntentRequest", raise(json!({ "appId": "risk" })));
    let refused = ("raise_intent".to_owned(), Some(ErrorCode::PermissionDenied));
    assert_eq!(uses(&desk), std::slice::from_ref(&refused));
    answer(
        &desk,
        &risk,
        &json!({ "context": { "type": "acme.limits" } }),
    );
    assert_eq!(uses(&desk), [refused, ("risk__GetLimits".to_owned(), None)]);
}

#[test]
fn a_tool_in_use_as_the_desk_ends_has_its_record() {
    let desk = desk();
    let agent = desk.joined("assistant");
    let _risk = risk(&desk);
    let asked = ask_limits(&desk, &agent);
    assert!(asked.is_waiting());
    desk.runtime.exiting();
    assert_eq!(asked.error().0, ErrorCode::Unavailable);
    let ended = ("risk__GetLimits".to_owned(), Some(ErrorCode::Unavailable));
    assert_eq!(uses(&desk), [ended]);
}

#[test]
fn a_channel_that_nobody_has_opened_has_no_context() {
    let desk = desk();
    let agent = desk.joined("assistant");
    let orders = json!({ "channelId": "acme.orders" });
    let answer = call(&desk, &agent, "get_context", &orders).ok();
    assert_eq!(answer, json!({ "context": null, "metadata": null }));
}

#[test]
fn an_agent_hears_of_other_windows_only_if_it_may_list_them() {
    let hears = |tools: Value| {
        let desk = desk_with(|manifest| {
            listed(manifest, "assistant")["agent"]["tools"] = tools;
        });
        let agent = desk.open("assistant");
        let own = desk.events.take();
        assert!(own.iter().any(|(_, audience)| audience.contains(&agent)));
        desk.open("blotter");
        let events = desk.events.take();
        events.iter().any(|(_, audience)| audience.contains(&agent))
    };
    assert!(hears(json!(["list_windows"])));
    assert!(!hears(json!(["arrange_windows"])));
}
