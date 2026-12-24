//! An agent gives up on a call that waits for the user: about letting it in, or about what the call
//! does.

use std::sync::{Arc, Barrier};
use std::thread;

use qordia_core::{InstanceId, Limit};
use qordia_permissions::Command;
use qordia_runtime::Caller;
use qordia_types::audit_event_v1::{ApprovalAnswer, AuditType};
use serde_json::json;

use crate::agents::records;
use crate::approvals::{answer, desk, is_asked, reason, shown};
use crate::entering::{agent, looks, uses};
use crate::support::Desk;

/// Has the program `me` give up on its call with the id `call`.
pub(crate) fn cancels(desk: &Desk, me: &InstanceId, call: &str) {
    let args = json!({ "callId": call });
    let cancelled = desk.call_as(&Caller::Bridge(me.clone()), Command::CancelTool, &args);
    cancelled.ok();
}

#[test]
fn a_program_that_gives_up_at_the_door_is_not_asked_about() {
    let desk = desk();
    let me = agent(&desk);
    let calls = ["a", "b"].map(|name| {
        let args = json!({ "name": "find_apps", "callId": name });
        (uses(&desk, &me, &args), name)
    });
    let [(first, one), (second, other)] = &calls;
    cancels(&desk, &me, one);
    assert_eq!(reason(first), "withdrawn");
    assert!(second.is_waiting() && is_asked(&desk), "it waits for more");
    cancels(&desk, &me, other);
    assert_eq!(reason(second), "withdrawn");
    assert!(!is_asked(&desk));
    assert!(
        desk.bridge.take_ended().is_empty(),
        "it waits at the door again"
    );
    assert!(looks(&desk, &me).is_waiting() && is_asked(&desk));
}

#[test]
fn a_program_that_gave_up_on_all_it_sent_may_send_as_much_again() {
    let desk = desk();
    let me = agent(&desk);
    let args = json!({ "name": "find_apps", "callId": "a" });
    for _ in 0..=Limit::SentAtDoor.max() {
        let asked = uses(&desk, &me, &args);
        assert!(is_asked(&desk));
        cancels(&desk, &me, "a");
        assert_eq!(reason(&asked), "withdrawn");
    }
    assert_eq!(desk.bridge.take_ended(), []);
}

#[test]
fn a_program_gives_up_on_a_call_while_it_is_let_in() {
    let desk = desk();
    let program = agent(&desk);
    let me = Caller::Bridge(program.clone());
    let open = json!({ "name": "open_app", "input": { "appId": "ladder" }, "callId": "a" });
    let asked = desk.call_as(&me, Command::CallTool, &open);
    // The desk answers this next, and it holds the desk up until the agent has given up on the other.
    let meeting = Arc::new(Barrier::new(2));
    let theirs = Arc::clone(&meeting);
    let holds_up = move |_| {
        theirs.wait();
        theirs.wait();
    };
    let look = json!({ "name": "find_apps" });
    let runtime = &desk.runtime;
    runtime.call(&me, Command::CallTool, &look, Box::new(holds_up));
    thread::scope(|threads| {
        threads.spawn(|| {
            meeting.wait();
            let args = json!({ "callId": "a" });
            runtime.call(&me, Command::CancelTool, &args, Box::new(drop));
            meeting.wait();
        });
        answer(&desk, ApprovalAnswer::AllowedOnce);
    });
    assert_eq!(reason(&asked), "withdrawn");
    assert!(!is_asked(&desk));
    looks(&desk, &program).ok();
}

#[test]
fn an_agent_gives_up_on_what_the_user_is_asked_about() {
    let desk = desk();
    let me = desk.joined("assistant");
    let input = json!({ "appId": "ladder" });
    let args = json!({ "name": "open_app", "input": input, "callId": "a" });
    let asked = desk.call(&me, Command::CallTool, &args);
    let (id, _) = shown(&desk);
    let other = json!({ "callId": "b" });
    desk.call(&me, Command::CancelTool, &other).ok();
    assert!(asked.is_waiting(), "that is another call");
    desk.call(&me, Command::CancelTool, &json!({ "callId": "a" }))
        .ok();
    assert_eq!(reason(&asked), "withdrawn");
    desk.runtime
        .answer_approval(&id, ApprovalAnswer::AllowedOnce);
    let [answered] = <[_; 1]>::try_from(records(&desk, AuditType::ApprovalAnswered)).unwrap();
    let answer = answered.approval.unwrap().answer;
    assert_eq!(answer, Some(ApprovalAnswer::Withdrawn));
}
