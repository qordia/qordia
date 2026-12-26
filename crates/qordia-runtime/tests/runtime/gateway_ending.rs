//! What an agent has under way outside the desk ends with it, with the user's session, and once nobody
//! reads it. A token for a server comes from the user's session.

use core::time::Duration;
use std::sync::Arc;
use std::thread;

use qordia_agents::UNREAD_WAIT;
use qordia_auth::ExposeSecret as _;
use qordia_core::InstanceId;
use qordia_permissions::Command;
use qordia_runtime::fakes::Wanted;
use qordia_runtime::{Caller, OutboundError, OutboundId, Reported};
use qordia_types::ErrorCode;
use qordia_types::audit_event_v1::{ApprovalAnswer, AuditType};
use serde_json::{Value, json};

use crate::agents::{desk_with, listed, records};
use crate::approvals::{answer, is_asked, reason, shown};
use crate::cancelling::cancels;
use crate::entering::agent as at_door;
use crate::gateway::{
    CLAUDE, NOTES, ask, call_of, desk, push_all, push_endpoints, reads, replying, report, send,
    sent,
};
use crate::support::{
    Answered, Desk, app, desk_for, manifest_signing_in, respond, sign_out, signed_in_on,
};

const LLAMA: &str = "https://llama.acme.example/api/chat";
const TEAM: &str = "https://models.acme.example/v1/chat";

/// Adds a model that takes a token of the user's.
fn push_team(manifest: &mut Value) {
    push_all(manifest);
    manifest["auth"]["scopes"] = json!(["trades", "documents", "models"]);
    let endpoints = manifest["agents"]["endpoints"].as_array_mut().unwrap();
    endpoints.push(json!({ "id": "team", "kind": "model", "url": TEAM,
        "auth": { "type": "broker", "scopes": ["models"] } }));
    listed(manifest, "assistant")["agent"]["endpoints"] = json!(["llama", "notes", "team"]);
}

/// A desk where alice has signed in, and its agent.
fn signed_in() -> (Desk, InstanceId) {
    let desk = desk_for(manifest_signing_in(push_team), Arc::default());
    signed_in_on(&desk);
    let agent = desk.joined("assistant");
    desk.host.take();
    (desk, agent)
}

fn cancel(desk: &Desk, agent: &InstanceId, call: &str) {
    let args = json!({ "callId": call });
    desk.call(agent, Command::CancelTool, &args).ok();
}

/// Checks that the desk ended the request `id`, whose one record, of the type `kind`, has `code`.
fn ended_with(desk: &Desk, id: OutboundId, kind: AuditType, code: Option<ErrorCode>) {
    assert!(matches!(desk.outbound.take()[..], [Wanted::Ended(over)] if over == id));
    let [record] = <[_; 1]>::try_from(records(desk, kind)).unwrap();
    assert_eq!(record.code, code);
}

#[test]
fn a_stream_ends_with_its_agent_and_the_session() {
    type End = fn(&Desk, &InstanceId);
    let ends: [(&str, End); 6] = [
        ("its page loads again", |desk, agent| {
            desk.runtime.fdc3_connect(agent, || {}).unwrap();
        }),
        ("its window closes", |desk, agent| {
            let args = json!({});
            desk.call(agent, Command::CloseWindow, &args).ok();
            desk.serve();
        }),
        ("the user stops it", |desk, _| {
            desk.runtime.stop_agent(&app("assistant"));
        }),
        ("the user signs out", |desk, _| drop(sign_out(desk))),
        ("the desk ends", |desk, _| desk.runtime.exiting()),
        ("the agent gives up", |desk, agent| cancel(desk, agent, "a")),
    ];
    for (why, end) in ends {
        let (desk, agent) = signed_in();
        let reply = send(&desk, &agent, "a", LLAMA, &ask());
        let id = sent(&desk);
        end(&desk, &agent);
        assert!(!reply.is_waiting(), "{why}");
        reply.refusal();
        let ended = desk.outbound.take();
        assert!(
            matches!(ended[..], [Wanted::Ended(over)] if over == id),
            "{why}: {ended:?}"
        );
        let [record] = <[_; 1]>::try_from(records(&desk, AuditType::ModelCalled)).unwrap();
        assert!(record.code.is_some(), "{why}");
        report(&desk, id, Reported::Began(200, Vec::new()));
        assert_eq!(records(&desk, AuditType::ModelCalled).len(), 1, "{why}");
    }
}

#[test]
fn a_model_has_not_failed_when_the_agent_reads_no_further() {
    for (said, code) in [("Up", None), ("", Some(ErrorCode::PermissionDenied))] {
        let (desk, agent, id) = replying(CLAUDE, &ask());
        reads(&desk, &agent, "a");
        report(&desk, id, Reported::Part(said.into()));
        let read = reads(&desk, &agent, "a");
        desk.outbound.take();
        cancel(&desk, &agent, "a");
        read.refusal();
        ended_with(&desk, id, AuditType::ModelCalled, code);
    }
}

#[test]
fn a_tool_has_been_used_once_its_answer_came_whole() {
    type End = fn(&Desk, &InstanceId, OutboundId);
    let ends: [(End, ErrorCode); 3] = [
        (
            |desk, agent, _| cancel(desk, agent, "a"),
            ErrorCode::PermissionDenied,
        ),
        (
            |desk, agent, _| {
                desk.runtime.fdc3_connect(agent, || {}).unwrap();
            },
            ErrorCode::Unavailable,
        ),
        (
            |desk, _, id| {
                let broke_off = OutboundError::Failed("it broke off".to_owned());
                report(desk, id, Reported::Over(Err(broke_off)));
            },
            ErrorCode::Unavailable,
        ),
    ];
    let answer = "data: {\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"content\":[]}}\n\n";
    for (end, code) in ends {
        for (said, code) in [(answer, None), (": keepalive\n\n", Some(code))] {
            let (desk, agent, id) = replying(NOTES, &call_of("search"));
            report(&desk, id, Reported::Part(said.into()));
            end(&desk, &agent, id);
            ended_with(&desk, id, AuditType::AgentCalled, code);
        }
    }
}

#[test]
fn a_locked_desk_goes_on_with_a_stream_and_begins_none() {
    let (desk, agent) = signed_in();
    let reply = send(&desk, &agent, "a", LLAMA, &ask());
    let id = sent(&desk);
    desk.idle();
    report(&desk, id, Reported::Began(200, Vec::new()));
    reply.ok();
    send(&desk, &agent, "b", LLAMA, &ask()).refusal();
    assert!(desk.outbound.take().is_empty());
}

#[test]
fn a_reply_that_nobody_reads_ends() {
    let (desk, agent) = desk();
    let reply = send(&desk, &agent, "a", CLAUDE, &ask());
    let id = sent(&desk);
    // A server may take its time to begin.
    desk.wait(UNREAD_WAIT);
    report(&desk, id, Reported::Began(200, Vec::new()));
    reply.ok();
    let half = json!({ "callId": "b", "body": "AA==" });
    desk.call(&agent, Command::GatewayWrite, &half).ok();
    desk.wait(UNREAD_WAIT.saturating_sub(Duration::from_millis(1)));
    assert!(desk.outbound.take().is_empty());
    desk.wait(Duration::from_millis(1));
    ended_with(&desk, id, AuditType::ModelCalled, Some(ErrorCode::Timeout));
    reads(&desk, &agent, "a").refusal();
    send(&desk, &agent, "b", CLAUDE, &json!({}));
    let [Wanted::Sent(_, request, _)] = &desk.outbound.take()[..] else {
        panic!("no request went out");
    };
    assert_eq!(request.body, b"{}", "without what it left unfinished");
}

#[test]
fn an_agent_gives_up_on_a_request_that_waits_for_the_user() {
    let (desk, agent) = desk();
    let reply = send(&desk, &agent, "a", NOTES, &call_of("delete"));
    cancel(&desk, &agent, "a");
    assert_eq!(reason(&reply), "withdrawn");
    assert!(!is_asked(&desk) && desk.outbound.take().is_empty());
}

#[test]
fn a_request_that_ends_just_after_the_users_yes_never_goes_out() {
    type End = fn(&Desk, &InstanceId);
    let ends: [(&str, End); 2] = [
        ("the agent gives up", |desk, agent| cancel(desk, agent, "a")),
        ("the user stops it", |desk, _| {
            desk.runtime.stop_agent(&app("assistant"));
        }),
    ];
    for (why, end) in ends {
        let (desk, agent) = desk();
        let reply = send(&desk, &agent, "a", NOTES, &call_of("delete"));
        let (approval, _) = shown(&desk);
        let (gate, runtime) = (desk.approver.hold_up(), &desk.runtime);
        thread::scope(|threads| {
            threads.spawn(|| runtime.answer_approval(&approval, ApprovalAnswer::AllowedOnce));
            gate.wait();
            end(&desk, &agent);
            gate.wait();
        });
        assert!(desk.outbound.take().is_empty(), "{why}");
        reply.refusal();
        let [record] = <[_; 1]>::try_from(records(&desk, AuditType::AgentCalled)).unwrap();
        assert!(record.code.is_some(), "{why}");
    }
}

#[test]
fn a_page_that_loaded_again_sends_nothing_that_the_last_one_asked() {
    let (desk, agent) = desk();
    let reply = send(&desk, &agent, "a", NOTES, &call_of("delete"));
    let (approval, _) = shown(&desk);
    desk.runtime.fdc3_connect(&agent, || {}).unwrap();
    desk.runtime
        .answer_approval(&approval, ApprovalAnswer::AllowedOnce);
    assert_eq!(reply.error().0, ErrorCode::Unavailable);
    assert!(desk.outbound.take().is_empty());
}

/// Has the program `me` send a request, as its call `a`.
fn over_the_bridge(desk: &Desk, me: &InstanceId) -> Answered {
    let args = json!({ "callId": "a", "method": "GET", "url": LLAMA, "headers": {}, "body": "" });
    desk.call_as(&Caller::Bridge(me.clone()), Command::GatewaySend, &args)
}

#[test]
fn a_program_sends_nothing_before_the_user_lets_it_in() {
    let desk = desk_with(|manifest| {
        push_endpoints(manifest);
        listed(manifest, "prices")["agent"]["endpoints"] = json!(["llama"]);
    });
    let me = at_door(&desk);
    let reply = over_the_bridge(&desk, &me);
    assert!(is_asked(&desk) && desk.outbound.take().is_empty());
    cancels(&desk, &me, "a");
    assert_eq!(reason(&reply), "withdrawn");
    let reply = over_the_bridge(&desk, &me);
    answer(&desk, ApprovalAnswer::AllowedOnce);
    let id = sent(&desk);
    report(&desk, id, Reported::Began(204, Vec::new()));
    assert_eq!(reply.ok()["status"], 204);
}

#[test]
fn a_server_of_the_firm_gets_a_token_of_the_users() {
    let (desk, agent) = signed_in();
    let reply = send(&desk, &agent, "a", TEAM, &ask());
    assert!(desk.outbound.take().is_empty(), "the token has yet to come");
    respond(&desk);
    let [Wanted::Sent(id, _, Some((header, token)))] = &desk.outbound.take()[..] else {
        panic!("no request went out with a token");
    };
    assert_eq!(header, "authorization");
    let token = token.expose_secret();
    assert!(
        token.starts_with("Bearer alice's token for models"),
        "{token}"
    );
    report(&desk, *id, Reported::Began(200, Vec::new()));
    reply.ok();
    // The desk keeps the token, so the next request goes out at once.
    send(&desk, &agent, "b", TEAM, &ask());
    sent(&desk);
}

#[test]
fn a_request_without_its_token_never_goes_out() {
    let (desk, agent) = signed_in();
    let reply = send(&desk, &agent, "a", TEAM, &ask());
    sign_out(&desk);
    reply.refusal();
    assert!(desk.outbound.take().is_empty());
}
