//! The desk's agents: what each may do is the same from a page and over the bridge, through
//! `window.fdc3` and through the platform's calls, and each use of a tool has a record.

use std::sync::Arc;

use core::time::Duration;

use qordia_core::{InstanceId, Limit};
use qordia_permissions::Command;
use qordia_runtime::Caller;
use qordia_types::ErrorCode;
use qordia_types::audit_event_v1::{AuditRecord, AuditType};
use serde_json::{Value, json};

use crate::entering::let_in;
use crate::support::{Desk, desk_for, fixture_with, manifest_signing_in, signed_in_on};

const TOOLS: [&str; 4] = [
    "find_apps",
    "get_context",
    "list_windows",
    "risk__GetLimits",
];

/// Adds an agent in a window, `assistant`, one on the bridge, `prices`, and `risk`, with an intent
/// for agents.
pub(crate) fn push_agents(manifest: &mut Value) {
    let agent = |id: &str, kind: &str, details: Value| {
        json!({
            "appId": id, "title": id, "type": kind, "details": details,
            "permissions": ["windows.manage", "apps.launch"],
            "interop": {
                "userChannels": { "listensFor": ["fdc3.instrument"] },
                "appChannels": [{ "id": "acme.orders", "listensFor": ["fdc3.order"] }],
            },
            "agent": { "tools": TOOLS },
        })
    };
    let limits = json!({
        "contexts": ["fdc3.instrument"],
        "agent": { "description": "The limits of an instrument.", "risk": "read" },
    });
    let apps = [
        agent("assistant", "web", json!({ "url": "assistant/index.html" })),
        agent("prices", "other", json!({})),
        json!({
            "appId": "risk", "title": "Risk", "type": "web", "details": { "url": "risk/index.html" },
            "description": "Limits by instrument.",
            "interop": { "intents": { "listensFor": { "GetLimits": limits } } },
        }),
    ];
    manifest["apps"].as_array_mut().unwrap().extend(apps);
}

/// The entry of the app `id` in `manifest`.
pub(crate) fn listed<'a>(manifest: &'a mut Value, id: &str) -> &'a mut Value {
    let mut apps = manifest["apps"].as_array_mut().unwrap().iter_mut();
    apps.find(|app| app["appId"] == id).unwrap()
}

/// A desk with agents, which nobody signs in to.
pub(crate) fn desk() -> Desk {
    desk_with(|_| {})
}

/// [`desk`], with its manifest as `edit` leaves it.
pub(crate) fn desk_with(edit: impl FnOnce(&mut Value)) -> Desk {
    let manifest = fixture_with(|manifest| {
        push_agents(manifest);
        edit(manifest);
    });
    let desk = desk_for(manifest, Arc::default());
    desk.runtime.start();
    desk.serve();
    desk
}

/// Puts `instance` on the red user channel.
pub(crate) fn join_red(desk: &Desk, instance: &InstanceId) {
    let red = json!({ "channelId": "fdc3.channel.1" });
    desk.post(instance, "joinUserChannelRequest", &red);
}

pub(crate) fn instrument() -> Value {
    json!({ "type": "fdc3.instrument", "id": { "ticker": "AAPL" } })
}

pub(crate) fn broadcast(desk: &Desk, from: &InstanceId, channel: &str, context: &Value) {
    let payload = json!({ "channelId": channel, "context": context });
    desk.post(from, "broadcastRequest", &payload);
}

/// The payloads of what `instance` was sent since the last look, on the way it is on the desk.
pub(crate) fn sent_to(desk: &Desk, instance: &InstanceId) -> Vec<Value> {
    let sent = [desk.sent.take(), desk.bridge.sent.take()].concat();
    let its = sent.into_iter().filter(|(to, _)| to == instance.as_str());
    its.map(|(_, mut message)| message["payload"].take())
        .collect()
}

/// The records of `kind`.
pub(crate) fn records(desk: &Desk, kind: AuditType) -> Vec<AuditRecord> {
    let all = desk.audited.records().into_iter();
    all.filter(|record| record.type_ == kind).collect()
}

/// The tool of each use of one, and what came of it.
pub(crate) fn uses(desk: &Desk) -> Vec<(String, Option<ErrorCode>)> {
    let used = records(desk, AuditType::AgentCalled).into_iter();
    used.map(|record| (record.tool.unwrap().name, record.code))
        .collect()
}

#[test]
fn an_agent_reads_a_channel_through_fdc3_and_through_its_tool() {
    let desk = desk_for(manifest_signing_in(push_agents), Arc::default());
    signed_in_on(&desk);
    let (blotter, agent) = (desk.joined("blotter"), desk.joined("assistant"));
    broadcast(&desk, &blotter, "fdc3.channel.1", &instrument());
    join_red(&desk, &agent);
    sent_to(&desk, &agent);

    let read = json!({ "channelId": "fdc3.channel.1", "contextType": "fdc3.instrument" });
    desk.post(&agent, "getCurrentContextRequest", &read);
    let [over_fdc3] = <[Value; 1]>::try_from(sent_to(&desk, &agent)).unwrap();
    let call = json!({ "name": "get_context", "input": {} });
    let called = desk.call(&agent, Command::CallTool, &call).ok();
    assert_eq!(called, over_fdc3);
    assert_eq!(called["context"], instrument());
    assert_eq!(called["metadata"]["source"]["appId"], "blotter");
    let unseen = sent_to(&desk, &agent);
    assert!(unseen.is_empty(), "its page did not ask: {unseen:?}");

    let used = records(&desk, AuditType::AgentCalled);
    assert_eq!(used.len(), 2, "{used:?}");
    for record in used {
        let app = record.app.unwrap();
        assert_eq!(
            (app.id, app.instance),
            ("assistant".to_owned(), Some(agent.to_string()))
        );
        assert!(record.user.is_some(), "it names the user");
        let tool = record.tool.unwrap();
        assert_eq!(tool.name, "get_context");
        assert!(
            tool.input_bytes > Some(0) && tool.output_bytes > Some(0),
            "{tool:?}"
        );
        assert_eq!(record.code, None);
    }
}

#[test]
fn an_agent_changes_nothing_whichever_way_it_asks() {
    let desk = desk();
    let blotter = desk.joined("blotter");
    let listen = json!({ "channelId": "fdc3.channel.1", "contextType": null });
    desk.post(&blotter, "addContextListenerRequest", &listen);
    let chart = desk.joined("chart");
    let hears = json!({ "intent": "ViewChart" });
    desk.post(&chart, "addIntentListenerRequest", &hears);
    for caller in [
        Caller::App(desk.joined("assistant")),
        Caller::Bridge(let_in(&desk)),
    ] {
        let (Caller::App(agent) | Caller::Bridge(agent)) = &caller else {
            unreachable!("both are instances");
        };
        sent_to(&desk, agent);
        broadcast(&desk, agent, "fdc3.channel.1", &instrument());
        let raise = json!({ "intent": "ViewChart", "context": instrument(),
            "app": { "appId": "chart", "instanceId": chart.as_str() } });
        desk.post(agent, "raiseIntentRequest", &raise);
        let refused = sent_to(&desk, agent);
        let errors = [
            json!({ "error": "AccessDenied" }),
            json!({ "error": "ResolverUnavailable" }),
        ];
        assert_eq!(refused, errors);

        let direct = records(&desk, AuditType::AgentCalled);
        for name in ["share_context", "raise_intent"] {
            let call = json!({ "name": name, "input": {} });
            let refused = desk.call_as(&caller, Command::CallTool, &call).refusal();
            assert_eq!(refused.code, ErrorCode::PermissionDenied);
            assert_eq!(refused.details["reason"], "notListed");
        }
        let called = records(&desk, AuditType::AgentCalled).split_off(direct.len());
        let same = |record: &AuditRecord| {
            let (tool, app) = (record.tool.clone().unwrap(), record.app.clone());
            (
                tool.name,
                app,
                record.outcome,
                record.code,
                record.reason.clone(),
            )
        };
        let direct = &direct[direct.len() - 2..];
        assert_eq!(
            direct.iter().map(same).collect::<Vec<_>>(),
            called.iter().map(same).collect::<Vec<_>>()
        );
    }
    let nothing = sent_to(&desk, &blotter);
    assert!(nothing.is_empty(), "{nothing:?}");
}

#[test]
fn a_context_an_agent_may_not_read_never_reaches_it() {
    let desk = desk_with(|manifest| {
        manifest["apps"][2]["protection"] = json!({ "clipboard": "desk" });
    });
    let (blotter, ladder) = (desk.joined("blotter"), desk.joined("ladder"));
    let agent = desk.joined("assistant");
    join_red(&desk, &agent);
    let listen = json!({ "channelId": null, "contextType": null });
    desk.post(&agent, "addContextListenerRequest", &listen);
    for from in [&blotter, &ladder] {
        let other = json!({ "channelId": "acme.other" });
        desk.post(from, "getOrCreateChannelRequest", &other);
    }
    sent_to(&desk, &agent);

    let secret = json!({ "type": "fdc3.instrument", "id": { "ticker": "SECRET" } });
    broadcast(&desk, &ladder, "fdc3.channel.1", &secret);
    broadcast(&desk, &blotter, "acme.other", &secret);
    let contact = json!({ "type": "fdc3.contact", "id": { "email": "SECRET" } });
    broadcast(&desk, &blotter, "fdc3.channel.1", &contact);
    assert_eq!(sent_to(&desk, &agent), [] as [Value; 0]);

    let nothing = json!({ "context": null, "metadata": null });
    let red = json!({ "channelId": "fdc3.channel.1", "contextType": null });
    desk.post(&agent, "getCurrentContextRequest", &red);
    assert_eq!(sent_to(&desk, &agent), std::slice::from_ref(&nothing));
    let call = json!({ "name": "get_context" });
    let called = desk.call(&agent, Command::CallTool, &call);
    assert_eq!(called.ok(), nothing);

    let undeclared = json!({ "channelId": "acme.other", "contextType": null });
    desk.post(&agent, "getCurrentContextRequest", &undeclared);
    let denied = json!({ "error": "AccessDenied" });
    assert_eq!(sent_to(&desk, &agent), [denied]);
    let call = json!({ "name": "get_context", "input": { "channelId": "acme.other" } });
    let refused = desk.call(&agent, Command::CallTool, &call).refusal();
    assert_eq!(refused.details["reason"], "notForAgents");
    let denied = records(&desk, AuditType::PermissionDenied).into_iter();
    let denied: Vec<_> = denied
        .map(|record| record.permission.unwrap().command.unwrap())
        .collect();
    assert_eq!(denied, ["getCurrentContextRequest", "call_tool"]);
}

#[test]
fn a_context_an_agent_declares_reaches_it_with_a_record() {
    let desk = desk();
    let blotter = desk.joined("blotter");
    let agent = let_in(&desk);
    join_red(&desk, &agent);
    let listen = json!({ "channelId": null, "contextType": "fdc3.instrument" });
    desk.post(&agent, "addContextListenerRequest", &listen);
    sent_to(&desk, &agent);
    broadcast(&desk, &blotter, "fdc3.channel.1", &instrument());
    let heard = sent_to(&desk, &agent);
    assert_eq!(heard[0]["context"], instrument());
    let [received] = <[_; 1]>::try_from(records(&desk, AuditType::AgentReceived)).unwrap();
    let context = received.context.unwrap();
    assert_eq!(context.type_, "fdc3.instrument");
    assert_eq!(context.channel.as_deref(), Some("fdc3.channel.1"));
    assert_eq!(context.from, "blotter");
    assert_eq!(uses(&desk), [], "listening is no use of a tool");
}

#[test]
fn an_agent_over_its_call_limit_leaves_one_counted_record() {
    let desk = desk();
    let agent = desk.open("assistant");
    let most = Limit::AgentCallsPerMinute.max();
    let call = |command, args: &Value| desk.call(&agent, command, args);
    for _ in 0..most {
        call(Command::ListWindows, &json!({})).ok();
    }
    for _ in 0..5 {
        let refused = call(Command::ListWindows, &json!({})).refusal();
        assert_eq!(refused.code, ErrorCode::LimitExceeded);
        assert_eq!(refused.details["reason"], "tooManyCalls");
        call(Command::CallTool, &json!({ "name": "find_apps" })).refusal();
    }
    assert_eq!(uses(&desk).len(), most);
    desk.wait(Duration::from_mins(2));
    let mut used = records(&desk, AuditType::AgentCalled);
    let over = used.split_off(most);
    assert_eq!(over.len(), 1, "{over:?}");
    assert_eq!(over[0].code, Some(ErrorCode::LimitExceeded));
    assert_eq!(over[0].count.map(u64::from), Some(10));
    call(Command::ListWindows, &json!({})).ok();
}

#[test]
fn what_no_agent_may_do_uses_up_its_calls_but_listening_does_not() {
    let desk = desk();
    let agent = desk.joined("assistant");
    let most = Limit::AgentCallsPerMinute.max();
    for _ in 0..most / 2 {
        desk.post(&agent, "createPrivateChannelRequest", &json!({}));
        let unknown = json!({ "name": "format_disk" });
        desk.call(&agent, Command::CallTool, &unknown).refusal();
    }
    let read = json!({ "name": "get_context" });
    let refused = desk.call(&agent, Command::CallTool, &read).refusal();
    assert_eq!(refused.details["reason"], "tooManyCalls");
    sent_to(&desk, &agent);
    let listen = json!({ "channelId": null, "contextType": "fdc3.instrument" });
    desk.post(&agent, "addContextListenerRequest", &listen);
    let [listening] = <[Value; 1]>::try_from(sent_to(&desk, &agent)).unwrap();
    assert!(listening["listenerUUID"].is_string(), "{listening}");
}

#[test]
fn an_agents_instances_come_and_go_with_a_record_each() {
    let desk = desk();
    let agent = desk.joined("assistant");
    desk.runtime.fdc3_connect(&agent, || {}).unwrap();
    let program = let_in(&desk);
    desk.joined("blotter");
    desk.runtime.bridge_left(&program);
    let its = |kind| {
        let records = records(&desk, kind).into_iter();
        let ids = records.map(|record| record.app.unwrap().id);
        ids.collect::<Vec<_>>()
    };
    assert_eq!(its(AuditType::AgentConnected), ["assistant", "prices"]);
    assert_eq!(its(AuditType::AgentStopped), ["prices"]);
}
