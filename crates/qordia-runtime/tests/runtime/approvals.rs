//! What an agent changes waits for the user's yes, whichever way it asks, and anything but a yes from
//! the signed-in user is a no.

use core::time::Duration;
use std::sync::Arc;

use qordia_core::{ApprovalId, InstanceId};
use qordia_permissions::Command;
use qordia_runtime::Caller;
use qordia_types::ErrorCode;
use qordia_types::audit_event_v1::{ApprovalAnswer, AuditType};
use qordia_windows::ApprovalText;
use serde_json::{Value, json};

use crate::agent_tools::call;
use crate::agents::{broadcast, desk_with, instrument, push_agents, records, sent_to, uses};
use crate::bridge::joined as join_bridge;
use crate::entering::let_in;
use crate::layouts::opened;
use crate::support::{
    Answered, Desk, app, desk_for, fixture_with, manifest_signing_in, sign_out, signed_in_on,
};

const TOOLS: [&str; 12] = [
    "find_apps",
    "get_context",
    "list_windows",
    "share_context",
    "raise_intent",
    "open_app",
    "arrange_windows",
    "save_workspace",
    "restore_workspace",
    "notify",
    "risk__GetLimits",
    "risk__PlaceOrder",
];

/// [`push_agents`], whose agents may use every tool, with an intent that cannot be undone.
pub(crate) fn push_doers(manifest: &mut Value) {
    push_agents(manifest);
    let_do(manifest);
}

/// Has the agents in `manifest` do everything.
fn let_do(manifest: &mut Value) {
    for listed in manifest["apps"].as_array_mut().unwrap() {
        if listed.get("agent").is_some() {
            listed["agent"]["tools"] = json!(TOOLS);
            listed["permissions"] = json!(["windows.manage", "apps.launch", "workspaces.manage"]);
        }
        if listed["appId"] == "risk" {
            listed["interop"]["intents"]["listensFor"]["PlaceOrder"] = json!({
                "contexts": ["fdc3.order"],
                "agent": { "description": "Places an order.", "risk": "irreversible" },
            });
        }
    }
}

/// A desk whose agents may do everything, where nobody signs in.
pub(crate) fn desk() -> Desk {
    desk_with(let_do)
}

/// [`desk`], where alice has signed in.
pub(crate) fn signed_in() -> Desk {
    let desk = desk_for(manifest_signing_in(push_doers), Arc::default());
    signed_in_on(&desk);
    desk
}

/// Has `agent` ask to open the ladder.
pub(crate) fn open_ladder(desk: &Desk, agent: &InstanceId) -> Answered {
    call(desk, agent, "open_app", &json!({ "appId": "ladder" }))
}

/// The one approval that shows.
pub(crate) fn shown(desk: &Desk) -> (ApprovalId, ApprovalText) {
    let [shown] = <[_; 1]>::try_from(desk.approver.shown()).unwrap();
    shown
}

/// Whether the user is asked about anything.
pub(crate) fn is_asked(desk: &Desk) -> bool {
    !desk.approver.shown().is_empty()
}

/// The user gives `answer` to the one approval that shows.
pub(crate) fn answer(desk: &Desk, answer: ApprovalAnswer) {
    desk.runtime.answer_approval(&shown(desk).0, answer);
}

/// Whether the desk asked for a window of `id` since the last look.
pub(crate) fn opens(desk: &Desk, id: &str) -> bool {
    let asked = desk.host.take();
    opened(&asked).iter().any(|spec| spec.app == app(id))
}

pub(crate) fn reason(answered: &Answered) -> String {
    let refused = answered.refusal();
    refused.details["reason"].as_str().unwrap().to_owned()
}

#[test]
fn a_tool_that_changes_something_runs_once_the_user_allows_it() {
    let desk = signed_in();
    let agent = desk.joined("assistant");
    desk.host.take();
    let asked = open_ladder(&desk, &agent);
    assert!(asked.is_waiting());
    assert!(!opens(&desk, "ladder"), "nobody has allowed it");
    let (id, text) = shown(&desk);
    assert_eq!(text.title, "assistant asks for your approval");
    assert_eq!(text.wants, "assistant wants to open Price Ladder");
    let about = [
        ("Agent", "assistant (assistant)"),
        ("App", "Price Ladder (ladder)"),
    ];
    let about = about.map(|(label, value)| (label.to_owned(), value.to_owned()));
    assert_eq!(text.about, about);
    assert_eq!(text.wait, "No answer in 60 seconds means no.");
    let notified = desk.notifier.take();
    assert_eq!(notified, [(text.title, text.wants)]);

    desk.runtime
        .answer_approval(&id, ApprovalAnswer::AllowedOnce);
    assert!(!is_asked(&desk), "its window is gone");
    assert!(opens(&desk, "ladder"));
}

#[test]
fn an_approval_and_its_answer_are_records_that_name_the_user() {
    let desk = signed_in();
    let agent = desk.joined("assistant");
    open_ladder(&desk, &agent);
    let (id, _) = shown(&desk);
    answer(&desk, ApprovalAnswer::AllowedOnce);
    let [asked] = <[_; 1]>::try_from(records(&desk, AuditType::ApprovalAsked)).unwrap();
    let [given] = <[_; 1]>::try_from(records(&desk, AuditType::ApprovalAnswered)).unwrap();
    for record in [&asked, &given] {
        assert_eq!(record.app.as_ref().unwrap().id, "assistant");
        assert_eq!(record.tool.as_ref().unwrap().name, "open_app");
        assert!(record.user.is_some(), "it names the user");
        let approval = record.approval.as_ref().unwrap();
        assert_eq!(approval.id, id.as_str());
    }
    let given = given.approval.unwrap().answer;
    assert_eq!(given, Some(ApprovalAnswer::AllowedOnce));
}

#[test]
fn an_allowed_call_answers_and_its_record_names_the_approval() {
    let desk = desk();
    let agent = desk.joined("assistant");
    let blotter = desk.joined("blotter");
    let listen = json!({ "channelId": "fdc3.channel.1", "contextType": null });
    desk.post(&blotter, "addContextListenerRequest", &listen);
    sent_to(&desk, &blotter);
    let input = json!({ "channelId": "fdc3.channel.1", "context": instrument() });
    let asked = call(&desk, &agent, "share_context", &input);
    let (id, text) = shown(&desk);
    assert_eq!(
        text.wants,
        "assistant wants to share data with the apps on Channel 1"
    );
    let written = text.written.unwrap();
    assert_eq!(written.by, "Written by assistant:");
    assert_eq!(
        written.fields,
        [("id.ticker".to_owned(), "AAPL".to_owned())]
    );
    assert_eq!(sent_to(&desk, &blotter), [] as [Value; 0]);
    answer(&desk, ApprovalAnswer::AllowedOnce);
    asked.ok();
    assert_eq!(sent_to(&desk, &blotter)[0]["context"], instrument());
    let [used] = <[_; 1]>::try_from(records(&desk, AuditType::AgentCalled)).unwrap();
    assert_eq!(used.code, None);
    assert_eq!(used.approval.unwrap().id, id.as_str());
}

#[test]
fn a_denied_tool_does_nothing_and_says_why() {
    let desk = desk();
    let agent = desk.joined("assistant");
    desk.host.take();
    let asked = open_ladder(&desk, &agent);
    answer(&desk, ApprovalAnswer::Denied);
    let refused = asked.refusal();
    assert_eq!(refused.code, ErrorCode::PermissionDenied);
    assert_eq!(refused.details["reason"], "denied");
    assert!(!opens(&desk, "ladder"));
    let denied = ("open_app".to_owned(), Some(ErrorCode::PermissionDenied));
    assert_eq!(uses(&desk), [denied]);
    let [record] = <[_; 1]>::try_from(records(&desk, AuditType::ApprovalAnswered)).unwrap();
    assert_eq!(
        record.approval.unwrap().answer,
        Some(ApprovalAnswer::Denied)
    );
}

#[test]
fn an_fdc3_request_waits_as_the_tool_does() {
    let desk = desk();
    let blotter = desk.joined("blotter");
    let listen = json!({ "channelId": "fdc3.channel.1", "contextType": null });
    desk.post(&blotter, "addContextListenerRequest", &listen);
    for caller in [desk.joined("assistant"), let_in(&desk)] {
        for given in [ApprovalAnswer::AllowedOnce, ApprovalAnswer::Denied] {
            sent_to(&desk, &caller);
            broadcast(&desk, &caller, "fdc3.channel.1", &instrument());
            assert_eq!(sent_to(&desk, &caller), [] as [Value; 0], "it waits");
            answer(&desk, given);
            let answered = sent_to(&desk, &caller);
            let heard = match given {
                ApprovalAnswer::AllowedOnce => json!({}),
                _ => json!({ "error": "AccessDenied" }),
            };
            assert_eq!(answered, [heard]);
        }
    }
    let used: Vec<_> = uses(&desk).into_iter().map(|(_, code)| code).collect();
    let no = Some(ErrorCode::PermissionDenied);
    assert_eq!(used, [None, no, None, no]);
}

/// Each request that changes something is given to the desktop agent again just as it was, so the
/// user is not asked about it twice.
#[test]
fn an_allowed_request_runs_as_it_was_whatever_it_holds() {
    let desk = desk();
    let chart = desk.joined("chart");
    let hears = json!({ "intent": "ViewChart" });
    desk.post(&chart, "addIntentListenerRequest", &hears);
    let agent = desk.joined("assistant");
    let context = json!({ "type": "fdc3.instrument", "id": { "ticker": "AAPL" }, "name": null,
        "price": 1.10, "big": 9_007_199_254_740_993_u64, "x": { "deep": [1, "two", null, {}] } });
    let requests = [
        (
            "broadcastRequest",
            json!({ "channelId": "fdc3.channel.1", "context": context }),
        ),
        (
            "clearContextRequest",
            json!({ "channelId": "fdc3.channel.1", "contextType": null }),
        ),
        (
            "openRequest",
            json!({ "app": { "appId": "ladder" }, "context": context }),
        ),
        (
            "raiseIntentRequest",
            json!({ "intent": "ViewChart", "context": context,
            "app": { "appId": "chart", "instanceId": chart.as_str() } }),
        ),
    ];
    for (kind, payload) in requests {
        desk.post(&agent, kind, &payload);
        answer(&desk, ApprovalAnswer::AllowedOnce);
        assert!(!is_asked(&desk), "{kind} asks once");
    }
    let refused = uses(&desk).into_iter().filter(|(_, code)| code.is_some());
    assert_eq!(refused.count(), 0);
}

#[test]
fn anything_but_a_yes_is_a_no() {
    type End = fn(&Desk, &InstanceId);
    let ends: [(&str, ApprovalAnswer, End); 7] = [
        ("noAnswer", ApprovalAnswer::TimedOut, |desk, _| {
            desk.presence.set(Duration::ZERO);
            desk.runtime.tick();
            desk.wait(Duration::from_secs(60));
        }),
        ("closed", ApprovalAnswer::Closed, |desk, _| {
            answer(desk, ApprovalAnswer::Closed);
        }),
        ("needsApproval", ApprovalAnswer::Failed, |desk, _| {
            answer(desk, ApprovalAnswer::Failed);
        }),
        ("sessionEnded", ApprovalAnswer::SessionEnded, |desk, _| {
            desk.presence.set(Duration::from_mins(15));
            desk.wait(Duration::from_secs(30));
        }),
        ("sessionEnded", ApprovalAnswer::SessionEnded, |desk, _| {
            sign_out(desk);
        }),
        ("sessionEnded", ApprovalAnswer::SessionEnded, |desk, _| {
            desk.runtime.quit();
        }),
        ("stopped", ApprovalAnswer::AgentStopped, |desk, _| {
            desk.runtime.stop_agent(&app("assistant"));
        }),
    ];
    for (why, recorded, end) in ends {
        let desk = signed_in();
        // The desk locks in half a minute.
        let idle = Duration::from_secs(14 * 60 + 30);
        desk.presence.set(idle);
        desk.wait(idle);
        let agent = desk.joined("assistant");
        let asked = open_ladder(&desk, &agent);
        let (id, _) = shown(&desk);
        desk.host.take();
        end(&desk, &agent);
        assert!(!asked.is_waiting(), "{recorded:?}");
        assert_eq!(reason(&asked), why, "{recorded:?}");
        assert!(!is_asked(&desk), "{recorded:?}");
        // Too late, whatever the user does in a window that is closing.
        desk.runtime
            .answer_approval(&id, ApprovalAnswer::AllowedOnce);
        assert!(!opens(&desk, "ladder"), "{recorded:?}");
        let [record] = <[_; 1]>::try_from(records(&desk, AuditType::ApprovalAnswered)).unwrap();
        assert_eq!(record.approval.unwrap().answer, Some(recorded));
    }
}

#[test]
fn an_agent_that_leaves_waits_for_nothing() {
    let desk = desk();
    let page = desk.joined("assistant");
    let asked = open_ladder(&desk, &page);
    // Its page loads again.
    desk.runtime.fdc3_connect(&page, || {}).unwrap();
    assert_eq!(asked.error().0, ErrorCode::Unavailable);
    let program = let_in(&desk);
    broadcast(&desk, &program, "fdc3.channel.1", &instrument());
    shown(&desk);
    desk.runtime.bridge_left(&program);
    assert!(!is_asked(&desk));
    let answers = records(&desk, AuditType::ApprovalAnswered).into_iter();
    let answers: Vec<_> = answers.map(|it| it.approval.unwrap().answer).collect();
    let (left, entered) = (ApprovalAnswer::AgentLeft, ApprovalAnswer::AllowedOnce);
    assert_eq!(answers, [left, entered, left].map(Some));
    desk.wait(Duration::from_secs(1));
    assert_eq!(records(&desk, AuditType::AgentCalled).len(), 2);
}

#[test]
fn an_approval_lasts_to_the_second_and_no_longer() {
    let desk = desk();
    let agent = desk.joined("assistant");
    let asked = open_ladder(&desk, &agent);
    desk.wait(Duration::from_millis(59_999));
    assert!(asked.is_waiting());
    desk.wait(Duration::from_millis(1));
    assert_eq!(reason(&asked), "noAnswer");
}

#[test]
fn a_headless_desk_refuses_at_once() {
    let mut desk = desk_for(fixture_with(push_doers), Arc::default());
    desk.runtime = desk.runtime.with_headless(true);
    desk.runtime.start();
    let program = Caller::Bridge(join_bridge(&desk));
    let share = json!({ "name": "share_context",
        "input": { "channelId": "fdc3.channel.1", "context": instrument() } });
    let refused = desk.call_as(&program, Command::CallTool, &share);
    assert_eq!(reason(&refused), "needsApproval");
    assert!(!is_asked(&desk));
    assert_eq!(records(&desk, AuditType::ApprovalAsked), []);
}

#[test]
fn no_call_answers_an_approval() {
    let desk = signed_in();
    let agent = desk.joined("assistant");
    let dock = desk.open("dock");
    let asked = open_ladder(&desk, &agent);
    let (id, _) = shown(&desk);
    let given = json!({ "id": id.as_str(), "approval": id.as_str(), "answer": "allowedOnce",
        "yes": true, "index": 0 });
    let every = Command::ALL.iter();
    for &command in every.filter(|command| **command != Command::SignOut) {
        for caller in [Caller::Module(dock.clone()), Caller::App(dock.clone())] {
            desk.call_as(&caller, command, &given);
        }
        desk.call(&agent, command, &given);
        assert!(asked.is_waiting(), "{command:?}");
    }
    assert_eq!(shown(&desk).0, id);
}
