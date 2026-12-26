//! The gateway: what an agent asks of models and MCP servers outside the desk goes where the manifest
//! lets it, signed in by the desk, and comes back as the agent reads it.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use qordia_auth::{ExposeSecret as _, SecretStore as _, agent_entry};
use qordia_core::{InstanceId, Limit};
use qordia_permissions::Command;
use qordia_runtime::fakes::Wanted;
use qordia_runtime::{OutboundError, OutboundId, OutboundReport, Reported};
use qordia_types::ErrorCode;
use qordia_types::audit_event_v1::{ApprovalAnswer, AuditType};
use serde_json::{Value, json};

use crate::agents::{desk_with, listed, push_agents, records};
use crate::approvals::{answer, is_asked, reason, shown};
use crate::support::{Answered, Desk, app};

pub(crate) const CLAUDE: &str = "https://api.anthropic.com/v1/messages";
pub(crate) const NOTES: &str = "https://notes.acme.example/mcp";

/// Adds a model that takes a key, one that takes none, and an MCP server, which the agent `assistant`
/// may use.
pub(crate) fn push_endpoints(manifest: &mut Value) {
    manifest["agents"] = json!({ "endpoints": [
        { "id": "claude", "kind": "model", "url": "https://api.anthropic.com/v1/",
          "auth": { "type": "key", "header": "x-api-key" } },
        { "id": "llama", "kind": "model", "url": "https://llama.acme.example/", "auth": { "type": "none" } },
        { "id": "notes", "kind": "mcp", "url": NOTES, "auth": { "type": "none" },
          "tools": { "search": { "risk": "read" }, "delete": { "risk": "irreversible" }, "drop": { "risk": "change" } } },
    ] });
    let agent = &mut listed(manifest, "assistant")["agent"];
    agent["endpoints"] = json!(["claude", "llama", "notes"]);
    agent["tools"] = json!(["find_apps", "notes__search", "notes__delete"]);
}

/// A desk where nobody signs in, whose user keeps a key for `claude`, and its agent.
pub(crate) fn desk() -> (Desk, InstanceId) {
    let desk = desk_with(push_endpoints);
    let manifest = desk.runtime.manifest();
    let entry = agent_entry(manifest.desk_id(), &manifest.endpoints()[0].url);
    desk.secrets.save(&entry, &"sk-real".into()).unwrap();
    let agent = desk.joined("assistant");
    desk.host.take();
    (desk, agent)
}

/// Has `agent` send `body` to `url`, as its request `call`.
pub(crate) fn send(
    desk: &Desk,
    agent: &InstanceId,
    call: &str,
    url: &str,
    body: &Value,
) -> Answered {
    let args = json!({
        "callId": call, "method": "POST", "url": url,
        "headers": { "content-type": "application/json", "x-api-key": "placeholder" },
        "body": STANDARD.encode(body.to_string()),
    });
    desk.call(agent, Command::GatewaySend, &args)
}

/// Has `agent` read on in the reply to `call`.
pub(crate) fn reads(desk: &Desk, agent: &InstanceId, call: &str) -> Answered {
    desk.call(agent, Command::GatewayRead, &json!({ "callId": call }))
}

/// What came of the exchange `id`.
pub(crate) fn report(desk: &Desk, id: OutboundId, what: Reported) {
    desk.runtime.on_outbound_report(OutboundReport { id, what });
}

/// A desk where `url` has begun its reply to the request `a` of the agent, of this `body`.
pub(crate) fn replying(url: &str, body: &Value) -> (Desk, InstanceId, OutboundId) {
    let (desk, agent) = desk();
    send(&desk, &agent, "a", url, body);
    let id = sent(&desk);
    report(&desk, id, Reported::Began(200, Vec::new()));
    (desk, agent, id)
}

/// The one request that went out since the last look.
pub(crate) fn sent(desk: &Desk) -> OutboundId {
    let [Wanted::Sent(id, ..)] = desk.outbound.take()[..] else {
        panic!("no request went out");
    };
    id
}

pub(crate) fn call_of(tool: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": tool, "arguments": { "type": "note", "title": "Q3" } } })
}

pub(crate) fn ask() -> Value {
    json!({ "model": "claude-opus-5-6", "messages": [], "stream": true })
}

#[test]
fn an_agent_finds_its_endpoints_and_no_other_app_does() {
    let (desk, agent) = desk();
    let endpoints = desk.call(&agent, Command::ListEndpoints, &json!({})).ok();
    let theirs = json!([
        { "id": "claude", "kind": "model", "url": "https://api.anthropic.com/v1/", "tools": [] },
        { "id": "llama", "kind": "model", "url": "https://llama.acme.example/", "tools": [] },
        { "id": "notes", "kind": "mcp", "url": NOTES, "tools": ["delete", "search"] },
    ]);
    assert_eq!(endpoints, theirs);
    assert!(desk.outbound.take().is_empty(), "it asked nobody there");
    let blotter = desk.open("blotter");
    let refused = desk.call(&blotter, Command::ListEndpoints, &json!({}));
    assert_eq!(refused.error().0, ErrorCode::PermissionDenied);
}

#[test]
fn a_request_goes_out_whole_and_signed_in_by_the_desk() {
    let (desk, agent) = desk();
    let whole = ask().to_string();
    let (first, rest) = whole.split_at(10);
    let args = json!({ "callId": "a", "body": STANDARD.encode(first) });
    desk.call(&agent, Command::GatewayWrite, &args).ok();
    let args = json!({ "callId": "a", "method": "POST", "url": CLAUDE,
        "headers": { "anthropic-version": "2023-06-01", "x-api-key": "placeholder" },
        "body": STANDARD.encode(rest) });
    desk.call(&agent, Command::GatewaySend, &args);
    let [Wanted::Sent(_, request, Some((header, key)))] = &desk.outbound.take()[..] else {
        panic!("no request went out with a key");
    };
    assert_eq!(
        (header.as_str(), key.expose_secret()),
        ("x-api-key", "sk-real")
    );
    assert_eq!(request.body, whole.as_bytes());
    assert_eq!(
        request.headers.keys().collect::<Vec<_>>(),
        ["anthropic-version"]
    );
}

const STREAM: &str = concat!(
    r#"data: {"type":"message_start","message":{"usage":{"input_tokens":9,"output_tokens":1}}}"#,
    "\n\n",
    r#"data: {"type":"message_delta","usage":{"output_tokens":7}}"#,
    "\n\n",
);

#[test]
fn a_model_answers_as_the_agent_reads() {
    let (desk, agent) = desk();
    let reply = send(&desk, &agent, "a", CLAUDE, &ask());
    let id = sent(&desk);
    assert!(reply.is_waiting());
    reads(&desk, &agent, "a").refusal();
    let headers = [("request-id", "r1"), ("set-cookie", "s=1")];
    let headers = headers.map(|(name, value)| (name.to_owned(), value.to_owned()));
    report(&desk, id, Reported::Began(200, headers.to_vec()));
    let began = json!({ "status": 200, "headers": [["request-id", "r1"]] });
    assert_eq!(reply.ok(), began);
    assert!(desk.outbound.take().is_empty(), "nobody read on yet");

    let read = reads(&desk, &agent, "a");
    assert!(matches!(desk.outbound.take()[..], [Wanted::More(more)] if more == id));
    let twice = reads(&desk, &agent, "a");
    assert_eq!(twice.error().0, ErrorCode::InvalidInput);
    report(&desk, id, Reported::Part(STREAM.into()));
    assert_eq!(read.ok(), json!(STANDARD.encode(STREAM)));
}

#[test]
fn a_call_of_a_model_is_recorded_as_it_ends() {
    let (desk, agent, id) = replying(CLAUDE, &ask());
    reads(&desk, &agent, "a");
    report(&desk, id, Reported::Part(STREAM.into()));
    assert_eq!(records(&desk, AuditType::ModelCalled).len(), 0);
    let end = reads(&desk, &agent, "a");
    report(&desk, id, Reported::Over(Ok(())));
    assert_eq!(end.ok(), Value::Null);
    let asked = &desk.outbound.take()[..];
    assert!(matches!(asked, [.., Wanted::Ended(over)] if *over == id));

    let [record] = <[_; 1]>::try_from(records(&desk, AuditType::ModelCalled)).unwrap();
    assert_eq!(record.code, None);
    let endpoint = record.endpoint.unwrap();
    assert_eq!(
        (endpoint.id.as_str(), endpoint.status),
        ("claude", Some(200))
    );
    let model = record.model.unwrap();
    assert_eq!(model.name.as_deref(), Some("claude-opus-5-6"));
    let tokens = (model.input_tokens, model.output_tokens);
    assert_eq!(tokens, (Some(9), Some(7)));
}

#[test]
fn a_request_that_may_not_go_out_never_does() {
    let (desk, agent) = desk();
    let elsewhere = "https://evil.example/v1/messages?key=secret";
    let refused = send(&desk, &agent, "a", elsewhere, &ask());
    assert_eq!(reason(&refused), "noEndpoint");
    let [record] = <[_; 1]>::try_from(records(&desk, AuditType::PermissionDenied)).unwrap();
    let why = record.reason.unwrap();
    assert!(why.ends_with(": https://evil.example"), "{why}");
    for (tool, why) in [("drop", "notListed"), ("rename", "notForAgents")] {
        let unlisted = send(&desk, &agent, "b", NOTES, &call_of(tool));
        assert_eq!(reason(&unlisted), why);
    }
    desk.secrets.hide(true);
    assert_eq!(reason(&send(&desk, &agent, "c", CLAUDE, &ask())), "noKey");
    desk.runtime.stop_agent(&app("assistant"));
    desk.serve();
    send(&desk, &agent, "d", CLAUDE, &ask()).refusal();
    let wanted = desk.outbound.take();
    let went = wanted.iter().any(|it| matches!(it, Wanted::Sent(..)));
    assert!(!went, "{wanted:?}");
}

#[test]
fn a_page_joins_the_desk_before_it_asks_outside() {
    let (desk, _) = desk();
    let agent = desk.open("assistant");
    let args = json!({ "callId": "a", "body": "" });
    let refused = desk.call(&agent, Command::GatewayWrite, &args);
    assert_eq!(refused.error().0, ErrorCode::Unavailable);
    let refused = send(&desk, &agent, "a", CLAUDE, &ask());
    assert_eq!(refused.error().0, ErrorCode::Unavailable);
}

#[test]
fn a_tool_outside_waits_for_the_users_approval() {
    let (desk, agent) = desk();
    let reply = send(&desk, &agent, "a", NOTES, &call_of("delete"));
    let (_, text) = shown(&desk);
    assert!(text.wants.contains("“delete”"), "{}", text.wants);
    let server = (
        "Server".to_owned(),
        "notes (https://notes.acme.example)".to_owned(),
    );
    assert!(text.about.contains(&server), "{:?}", text.about);
    let written = [("title", "Q3"), ("type", "note")];
    let written = written.map(|(name, value)| (name.to_owned(), value.to_owned()));
    assert_eq!(text.written.unwrap().fields, written);
    assert!(reply.is_waiting() && desk.outbound.take().is_empty());
    answer(&desk, ApprovalAnswer::Denied);
    assert_eq!(reason(&reply), "denied");
    assert!(desk.outbound.take().is_empty());

    let reply = send(&desk, &agent, "a", NOTES, &call_of("delete"));
    answer(&desk, ApprovalAnswer::AllowedOnce);
    let id = sent(&desk);
    report(&desk, id, Reported::Began(500, Vec::new()));
    reply.ok();
    let read = reads(&desk, &agent, "a");
    report(&desk, id, Reported::Part(b"oops".to_vec()));
    read.ok();
    reads(&desk, &agent, "a");
    report(&desk, id, Reported::Over(Ok(())));
    let [denied, failed] = <[_; 2]>::try_from(records(&desk, AuditType::AgentCalled)).unwrap();
    assert_eq!(denied.code, Some(ErrorCode::PermissionDenied));
    assert_eq!(denied.endpoint.unwrap().id, "notes");
    assert!(denied.approval.is_some());
    assert_eq!(failed.code, Some(ErrorCode::Unavailable));
    assert!(failed.approval.is_some());
    assert_eq!(failed.endpoint.unwrap().status, Some(500));
    let tool = failed.tool.unwrap();
    assert_eq!(
        (tool.name.as_str(), tool.output_bytes),
        ("notes__delete", Some(4))
    );
}

#[test]
fn a_tool_that_reads_goes_out_at_once_and_the_protocol_has_no_record() {
    let (desk, agent) = desk();
    let list = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });
    for (call, body) in [("a", list), ("b", call_of("search"))] {
        let reply = send(&desk, &agent, call, NOTES, &body);
        let failed = OutboundError::Failed("connection reset".to_owned());
        report(&desk, sent(&desk), Reported::Over(Err(failed)));
        assert_eq!(reply.error().0, ErrorCode::Unavailable);
        desk.outbound.take();
    }
    assert!(!is_asked(&desk));
    let [used] = <[_; 1]>::try_from(records(&desk, AuditType::AgentCalled)).unwrap();
    assert_eq!(used.tool.unwrap().name, "notes__search");
    assert_eq!(used.code, Some(ErrorCode::Unavailable));
}

#[test]
fn what_an_agent_has_under_way_is_bounded() {
    let (desk, agent) = desk();
    let most = Limit::GatewayStreamsPerAgent.max();
    let calls: Vec<_> = (0..=most).map(|n| n.to_string()).collect();
    let (last, first) = calls.split_last().unwrap();
    for call in first {
        assert!(send(&desk, &agent, call, CLAUDE, &ask()).is_waiting());
    }
    let same = send(&desk, &agent, &first[0], CLAUDE, &ask());
    assert_eq!(same.error().0, ErrorCode::InvalidInput);
    let over = send(&desk, &agent, last, CLAUDE, &ask());
    assert_eq!(over.error().0, ErrorCode::LimitExceeded);
    // The user is not asked for what has no room.
    let tool = send(&desk, &agent, last, NOTES, &call_of("delete"));
    assert_eq!(tool.error().0, ErrorCode::LimitExceeded);
    assert!(!is_asked(&desk));
    for _ in most + 3..Limit::GatewayRequestsPerMinute.max() {
        send(&desk, &agent, last, CLAUDE, &ask());
    }
    let refused = send(&desk, &agent, last, CLAUDE, &ask());
    assert_eq!(reason(&refused), "tooManyRequests");
}

#[test]
fn what_an_agent_writes_is_bounded() {
    let (desk, agent) = desk();
    let write = |call: &str, body: &str| {
        let args = json!({ "callId": call, "body": body });
        desk.call(&agent, Command::GatewayWrite, &args)
    };
    assert_eq!(write("a", "no Base64").error().0, ErrorCode::InvalidInput);
    let most = Limit::GatewayPartBytes.max();
    let over = write("a", &STANDARD.encode(vec![0; most + 1]));
    assert_eq!(over.error().0, ErrorCode::LimitExceeded);
    let part = STANDARD.encode(vec![0; most]);
    for call in ["a", "b"] {
        for _ in 0..Limit::ModelRequestBytes.max() / most {
            write(call, &part).ok();
        }
        assert_eq!(write(call, "AA==").error().0, ErrorCode::LimitExceeded);
    }
    assert_eq!(write("c", "AA==").error().0, ErrorCode::LimitExceeded);
    // It may begin so many bodies, even empty ones.
    for call in 3..=Limit::GatewayStreamsPerAgent.max() {
        write(&call.to_string(), "").ok();
    }
    assert_eq!(write("d", "").error().0, ErrorCode::LimitExceeded);
}

#[test]
fn a_reply_has_an_end() {
    let (desk, agent, id) = replying(CLAUDE, &ask());
    let part = vec![0; Limit::GatewayPartBytes.max()];
    for _ in 0..Limit::GatewayReplyBytes.max() / part.len() {
        let read = reads(&desk, &agent, "a");
        report(&desk, id, Reported::Part(part.clone()));
        read.ok();
    }
    let read = reads(&desk, &agent, "a");
    report(&desk, id, Reported::Part(vec![0]));
    assert_eq!(read.error().0, ErrorCode::LimitExceeded);
    assert!(matches!(desk.outbound.take().last(), Some(Wanted::Ended(over)) if *over == id));
}

/// The same for a desk where people sign in.
pub(crate) fn push_all(manifest: &mut Value) {
    push_agents(manifest);
    push_endpoints(manifest);
}
