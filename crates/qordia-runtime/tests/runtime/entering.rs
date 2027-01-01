//! An agent's program waits at the desk's door until the user lets it in, and the desk says which
//! program that is.

use qordia_agents::Refusal;
use qordia_core::{InstanceId, Limit};
use qordia_permissions::Command;
use qordia_runtime::{Caller, Joining, RuntimeError};
use qordia_types::ErrorCode;
use qordia_types::audit_event_v1::{ApprovalAnswer, AuditType};
use serde_json::{Value, json};

use crate::agents::records;
use crate::approvals::{answer, desk, is_asked, reason, shown, signed_in};
use crate::bridge::AS_APP;
use crate::cancelling::cancels;
use crate::support::{Answered, Desk, app, sign_out};

const CLIENT: &str = r"C:\Program Files\Claude\claude.exe";
const NODE: &str = r"C:\Program Files\nodejs\node.exe";
const DESKTOP: &str = r"C:\Windows\explorer.exe";

/// The agent `prices` over the bridge, in the program that `chain` leads to.
fn agent_in(desk: &Desk, chain: &[&str]) -> InstanceId {
    let chain = || chain.iter().map(|path| (*path).to_owned()).collect();
    let joining = Joining {
        as_agent: true,
        chain: &chain,
        ..AS_APP
    };
    let joined = desk
        .runtime
        .bridge_join(&app("prices"), joining, |_| {})
        .unwrap();
    joined.0
}

pub(crate) fn agent(desk: &Desk) -> InstanceId {
    agent_in(desk, &[NODE, CLIENT, DESKTOP])
}

/// The agent `prices` over the bridge, which the user let in if the desk asks one.
pub(crate) fn let_in(desk: &Desk) -> InstanceId {
    let me = agent(desk);
    post(desk, &me, "getInfoRequest", &json!({}));
    if is_asked(desk) {
        answer(desk, ApprovalAnswer::AllowedOnce);
    }
    desk.bridge.sent.take();
    me
}

/// Has the program `me` send an FDC3 request over the bridge.
fn post(desk: &Desk, me: &InstanceId, kind: &str, payload: &Value) {
    let request = desk.request(kind, payload);
    desk.runtime.bridge_post(me, &request).unwrap();
}

/// Has the program `me` look up the desk's apps.
pub(crate) fn looks(desk: &Desk, me: &InstanceId) -> Answered {
    uses(desk, me, &json!({ "name": "find_apps" }))
}

/// Has the program `me` call a tool with `args`.
pub(crate) fn uses(desk: &Desk, me: &InstanceId, args: &Value) -> Answered {
    desk.call_as(&Caller::Bridge(me.clone()), Command::CallTool, args)
}

fn count(desk: &Desk, kind: AuditType) -> usize {
    records(desk, kind).len()
}

#[test]
fn an_agents_program_waits_until_the_user_lets_it_in() {
    let desk = desk();
    let me = agent(&desk);
    let tools = desk.call_as(&Caller::Bridge(me.clone()), Command::ListTools, &json!({}));
    assert_ne!(tools.ok(), json!([]));
    assert!(!is_asked(&desk), "it asked for nothing yet");
    assert_eq!(count(&desk, AuditType::BridgeConnected), 1);

    let first = desk.call_as(
        &Caller::Bridge(me.clone()),
        Command::ListEndpoints,
        &json!({}),
    );
    let (_, text) = shown(&desk);
    assert_eq!(text.wants, "prices wants to use your desk");
    let then = "It can then read what this desk lets it, and asks before it changes anything.";
    assert_eq!(text.then.as_deref(), Some(then));
    let about = [
        ("Agent", "prices (prices)"),
        ("Program", CLIENT),
        ("Through", NODE),
    ];
    let about = about.map(|(label, value)| (label.to_owned(), value.to_owned()));
    assert_eq!(text.about, about);
    let red = json!({ "channelId": "fdc3.channel.1" });
    post(&desk, &me, "joinUserChannelRequest", &red);
    post(&desk, &me, "getCurrentChannelRequest", &json!({}));
    let second = looks(&desk, &me);
    assert!(first.is_waiting() && second.is_waiting());
    assert_eq!(desk.bridge.sent.take(), []);
    assert_eq!(count(&desk, AuditType::AgentConnected), 0);

    answer(&desk, ApprovalAnswer::AllowedOnce);
    first.ok();
    second.ok();
    let sent = desk.bridge.sent.take();
    let current = sent
        .iter()
        .find(|(_, it)| it["type"] == "getCurrentChannelResponse");
    let current = &current.unwrap().1["payload"]["channel"];
    assert_eq!(current["id"], "fdc3.channel.1", "it joined that before");
    assert!(!is_asked(&desk));
    looks(&desk, &me).ok();
}

#[test]
fn the_records_name_the_program_that_was_let_in() {
    let desk = desk();
    let me = agent(&desk);
    looks(&desk, &me);
    answer(&desk, ApprovalAnswer::AllowedOnce);
    for kind in [
        AuditType::ApprovalAsked,
        AuditType::ApprovalAnswered,
        AuditType::AgentConnected,
    ] {
        let [record] = <[_; 1]>::try_from(records(&desk, kind)).unwrap();
        let program = record.program.unwrap();
        assert_eq!(program.path.as_deref(), Some(CLIENT), "{kind:?}");
        assert_eq!(program.through.as_deref(), Some(NODE));
        assert_eq!(record.app.unwrap().id, "prices");
        assert_eq!(record.tool, None);
    }
}

#[test]
fn a_no_ends_the_programs_connection() {
    let desk = desk();
    let me = agent(&desk);
    let asked = [looks(&desk, &me), looks(&desk, &me)];
    answer(&desk, ApprovalAnswer::Denied);
    for asked in asked {
        assert_eq!(reason(&asked), "denied");
    }
    let [(ended, why)] = <[_; 1]>::try_from(desk.bridge.take_ended()).unwrap();
    assert_eq!((ended, why.code), (me.clone(), ErrorCode::PermissionDenied));
    assert_eq!(looks(&desk, &me).error().0, ErrorCode::NotFound);
    assert_eq!(count(&desk, AuditType::AgentConnected), 0);
    desk.runtime.bridge_left(&me);
    assert_eq!(count(&desk, AuditType::AgentStopped), 0);
}

#[test]
fn what_the_user_allows_until_sign_out_is_that_program_only() {
    let desk = signed_in();
    let me = agent(&desk);
    looks(&desk, &me);
    let (_, covers) = shown(&desk).1.lasting.unwrap();
    let from_it = "Until then, prices could come back from this program without asking.";
    assert_eq!(covers, from_it);
    answer(&desk, ApprovalAnswer::AllowedUntilSignOut);
    desk.runtime.bridge_left(&me);

    looks(&desk, &agent(&desk)).ok();
    let other = agent_in(&desk, &[NODE, r"C:\tools\other.exe"]);
    assert!(looks(&desk, &other).is_waiting());
    answer(&desk, ApprovalAnswer::Denied);
    sign_out(&desk);
    crate::support::sign_in(&desk);
    assert!(looks(&desk, &agent(&desk)).is_waiting());
}

#[test]
fn a_program_that_the_desk_cannot_name_is_let_in_once_at_most() {
    let desk = signed_in();
    let me = agent_in(&desk, &[NODE, DESKTOP]);
    looks(&desk, &me);
    let (_, text) = shown(&desk);
    let program = ("Program".to_owned(), "The desk cannot tell".to_owned());
    assert_eq!(text.about[1], program);
    assert_eq!(text.lasting, None);
}

#[test]
fn a_program_at_the_door_sends_so_much_and_no_more() {
    let desk = desk();
    let me = agent(&desk);
    let sent: Vec<_> = (0..Limit::SentAtDoor.max())
        .map(|_| looks(&desk, &me))
        .collect();
    assert!(sent.iter().all(Answered::is_waiting));
    let last = looks(&desk, &me);
    for refused in sent.iter().chain([&last]) {
        assert_eq!(refused.error().0, ErrorCode::LimitExceeded);
    }
    assert_eq!(desk.bridge.take_ended().len(), 1);
    desk.runtime.bridge_left(&me);
    assert!(!is_asked(&desk), "nobody waits for the answer");
}

#[test]
fn what_the_desk_asks_for_a_call_that_waited_does_not_wait_again() {
    let desk = desk();
    let me = agent(&desk);
    let args = json!({ "name": "get_context", "input": { "channelId": "fdc3.channel.1" } });
    // Each has the desktop agent asked, so to count that too would be to count too many.
    let asked: Vec<_> = (0..=Limit::SentAtDoor.max() / 2)
        .map(|_| uses(&desk, &me, &args))
        .collect();
    post(&desk, &me, "getInfoRequest", &json!({}));
    answer(&desk, ApprovalAnswer::AllowedOnce);
    for asked in asked {
        asked.ok();
    }
    assert_eq!(desk.bridge.take_ended(), []);
}

#[test]
fn a_program_that_leaves_the_door_waits_for_nothing() {
    let desk = desk();
    let me = agent(&desk);
    let asked = looks(&desk, &me);
    desk.runtime.bridge_left(&me);
    assert!(!is_asked(&desk));
    asked.refusal();
    let [answered] = <[_; 1]>::try_from(records(&desk, AuditType::ApprovalAnswered)).unwrap();
    let answer = answered.approval.unwrap().answer;
    assert_eq!(answer, Some(ApprovalAnswer::AgentLeft));
}

#[test]
fn the_user_is_asked_about_one_program_of_an_agent_after_another() {
    let desk = desk();
    let programs = [agent(&desk), agent(&desk), agent(&desk)];
    let [one, other, idle] = &programs;
    let (first, second) = (looks(&desk, one), looks(&desk, other));
    let (id, _) = shown(&desk);
    let args = json!({ "name": "find_apps", "callId": "a" });
    let given_up = uses(&desk, idle, &args);
    cancels(&desk, idle, "a");
    assert_eq!(reason(&given_up), "withdrawn");
    desk.runtime.tick();
    assert_eq!(shown(&desk).0, id, "the first has no answer yet");

    answer(&desk, ApprovalAnswer::AllowedOnce);
    first.ok();
    assert!(second.is_waiting() && is_asked(&desk));
    answer(&desk, ApprovalAnswer::Denied);
    assert_eq!(reason(&second), "denied");
    assert!(!is_asked(&desk), "the third asks for nothing");
    let [(ended, _)] = <[_; 1]>::try_from(desk.bridge.take_ended()).unwrap();
    assert_eq!(ended, *other);
}

#[test]
fn the_user_stops_an_agent_that_is_at_the_door() {
    let desk = desk();
    let me = agent(&desk);
    desk.runtime.tick();
    let agents = desk.host.text().unwrap().agents.unwrap().agents;
    assert!(agents.iter().any(|agent| agent.app == app("prices")));
    let asked = [looks(&desk, &me), looks(&desk, &agent(&desk))];
    desk.runtime.stop_agent(&app("prices"));
    for asked in asked {
        assert_eq!(reason(&asked), "stopped");
    }
    assert_eq!(desk.bridge.take_ended().len(), 2);
    assert!(!is_asked(&desk));
}

#[test]
fn a_program_that_the_user_stops_hears_that_they_did() {
    let desk = desk();
    let me = let_in(&desk);
    desk.runtime.stop_agent(&app("prices"));
    let [(ended, why)] = <[_; 1]>::try_from(desk.bridge.take_ended()).unwrap();
    assert_eq!((ended, &why.details["reason"]), (me, &json!("stopped")));
    let again = desk.runtime.bridge_join(&app("prices"), AS_APP, |_| {});
    assert_eq!(again, Err(Refusal::Stopped.into()));
}

#[test]
fn a_program_at_the_door_leaves_with_the_user() {
    let leaves: [fn(&Desk); 2] = [|desk| drop(sign_out(desk)), |desk| desk.runtime.quit()];
    for leave in leaves {
        let desk = signed_in();
        let me = agent(&desk);
        let asked = looks(&desk, &me);
        leave(&desk);
        desk.runtime.tick();
        // Not a refusal, so it may come back once they do.
        assert_eq!(asked.error().0, ErrorCode::Unauthenticated);
        assert!(!is_asked(&desk));
        let [(_, why)] = <[_; 1]>::try_from(desk.bridge.take_ended()).unwrap();
        assert_eq!(why.code, ErrorCode::Unauthenticated);
    }
}

#[test]
fn only_an_agent_joins_as_one() {
    let desk = crate::bridge::desk();
    let as_agent = Joining {
        as_agent: true,
        ..AS_APP
    };
    let refused = desk
        .runtime
        .bridge_join(&app("prices"), as_agent, |_| panic!("not attached"));
    assert_eq!(refused, Err(RuntimeError::NotAnAgent(app("prices"))));
    let [record] = <[_; 1]>::try_from(records(&desk, AuditType::BridgeRejected)).unwrap();
    assert_eq!(record.code, Some(ErrorCode::PermissionDenied));
}
