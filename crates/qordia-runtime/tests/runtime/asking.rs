//! What the user is asked about what an agent changes, how the window says it, and what is refused
//! or done without asking.

use core::time::Duration;
use std::sync::Arc;

use qordia_core::Limit;
use qordia_permissions::Command;
use qordia_runtime::Caller;
use qordia_types::ErrorCode;
use qordia_types::audit_event_v1::{ApprovalAnswer, AuditType};
use qordia_windows::fakes::Request;
use serde_json::json;

use crate::agent_policy::policies;
use crate::agent_tools::call;
use crate::agents::{instrument, join_red, records, sent_to, uses};
use crate::approvals::{
    answer, desk, is_asked, open_ladder, opens, push_doers, reason, shown, signed_in,
};
use crate::bridge::joined as join_bridge;
use crate::layouts::{SAVED, saved};
use crate::support::{desk_for, fixture_with, sign_in, sign_out};

#[test]
fn what_the_user_allows_until_sign_out_is_not_asked_again() {
    let desk = signed_in();
    let agent = desk.joined("assistant");
    open_ladder(&desk, &agent);
    let (id, text) = shown(&desk);
    let (button, covers) = text.lasting.unwrap();
    assert_eq!(button, "Allow until sign-out");
    let again =
        "Until then, assistant could do this again with anything it writes, without asking.";
    assert_eq!(covers, again);
    desk.runtime
        .answer_approval(&id, ApprovalAnswer::AllowedUntilSignOut);
    desk.host.take();
    open_ladder(&desk, &agent);
    assert!(opens(&desk, "ladder"), "it opens another without asking");
    desk.post(
        &agent,
        "openRequest",
        &json!({ "app": { "appId": "ladder" } }),
    );
    assert!(opens(&desk, "ladder"), "and through FDC3");
    let other = call(&desk, &agent, "open_app", &json!({ "appId": "blotter" }));
    assert!(other.is_waiting(), "the user allowed another app");
    answer(&desk, ApprovalAnswer::Denied);

    // Locked and back, it is the same session.
    desk.idle();
    assert_eq!(reason(&open_ladder(&desk, &agent)), "sessionEnded");
    desk.come_back();
    desk.serve();
    open_ladder(&desk, &agent);
    assert!(!is_asked(&desk), "still allowed");
    sign_out(&desk);
    sign_in(&desk);
    desk.serve();
    let agent = desk.joined("assistant");
    assert!(open_ladder(&desk, &agent).is_waiting());
    assert_ne!(shown(&desk).0, id);
}

#[test]
fn some_answers_are_for_once() {
    let desk = desk();
    let agent = desk.joined("assistant");
    let order = json!({ "context": { "type": "fdc3.order" } });
    call(&desk, &agent, "risk__PlaceOrder", &order);
    let (id, text) = shown(&desk);
    assert_eq!(text.wants, "assistant wants Risk to handle PlaceOrder");
    assert_eq!(text.lasting, None, "what it does cannot be undone");
    // The window offers no such answer.
    desk.runtime
        .answer_approval(&id, ApprovalAnswer::AllowedUntilSignOut);
    let [record] = <[_; 1]>::try_from(records(&desk, AuditType::ApprovalAnswered)).unwrap();
    assert_eq!(
        record.approval.unwrap().answer,
        Some(ApprovalAnswer::Failed)
    );

    open_ladder(&desk, &agent);
    let (button, _) = shown(&desk).1.lasting.unwrap();
    assert_eq!(button, "Allow until the desk closes", "nobody signs in");
}

#[test]
fn policy_has_the_user_approve_reads_and_only_once() {
    let mut desk = desk_for(fixture_with(push_doers), Arc::default());
    desk.runtime = desk.runtime.with_approvals(&policies(
        json!({ "AgentApprovals": "read", "AgentStandingGrants": false }),
        json!({}),
    ));
    desk.runtime.start();
    desk.serve();
    let agent = desk.joined("assistant");
    let asked = call(&desk, &agent, "find_apps", &json!({}));
    assert!(asked.is_waiting());
    let text = shown(&desk).1;
    assert_eq!(
        text.wants,
        "assistant wants to look up the apps of your desk"
    );
    assert_eq!(text.lasting, None);
    answer(&desk, ApprovalAnswer::AllowedOnce);
    assert_ne!(asked.ok(), json!([]));
}

/// The answer to a raise that several apps handle names them, so it is a look at the desk's apps.
#[test]
fn an_intent_of_several_apps_is_asked_about_where_reads_are() {
    let mut desk = desk_for(fixture_with(push_doers), Arc::default());
    let machine = json!({ "AgentApprovals": "read" });
    desk.runtime = desk.runtime.with_approvals(&policies(machine, json!({})));
    desk.runtime.start();
    desk.serve();
    let agent = desk.joined("assistant");
    let raise = json!({ "intent": "ViewChart", "context": instrument() });
    let looks = "assistant wants to look up the apps of your desk";
    let asked = call(&desk, &agent, "raise_intent", &raise);
    assert_eq!(shown(&desk).1.wants, looks);
    answer(&desk, ApprovalAnswer::AllowedOnce);
    assert_eq!(asked.ok()["apps"].as_array().unwrap().len(), 2);

    desk.post(&agent, "raiseIntentRequest", &raise);
    sent_to(&desk, &agent);
    assert_eq!(shown(&desk).1.wants, looks);
    answer(&desk, ApprovalAnswer::Denied);
    let refused = json!({ "error": "ResolverUnavailable" });
    assert_eq!(sent_to(&desk, &agent), [refused]);

    desk.post(&agent, "raiseIntentRequest", &raise);
    answer(&desk, ApprovalAnswer::AllowedOnce);
    let given = sent_to(&desk, &agent).remove(0);
    assert_eq!(given["appIntent"]["apps"].as_array().unwrap().len(), 2);
    let (tool, no) = ("raise_intent".to_owned(), Some(ErrorCode::PermissionDenied));
    let ended = [(tool.clone(), None), (tool.clone(), no), (tool, None)];
    assert_eq!(uses(&desk), ended, "a choice has no result to wait for");
}

#[test]
fn the_window_shows_the_metadata_that_goes_with_a_context() {
    let desk = desk();
    let agent = desk.joined("assistant");
    let payload = json!({ "channelId": "fdc3.channel.1", "context": instrument(),
        "metadata": { "custom": { "note": "Sell" } } });
    desk.post(&agent, "broadcastRequest", &payload);
    let written = shown(&desk).1.written.unwrap().fields;
    let note = ("metadata.custom.note".to_owned(), "Sell".to_owned());
    assert_eq!(written.last(), Some(&note));
}

#[test]
fn an_agent_waits_for_one_answer_and_the_desk_for_so_many() {
    let most = Limit::PendingApprovals.max();
    let many = fixture_with(|manifest| {
        push_doers(manifest);
        let apps = manifest["apps"].as_array_mut().unwrap();
        let assistant = apps.iter().find(|app| app["appId"] == "assistant").cloned();
        apps.extend((0..most).map(|at| {
            let mut agent = assistant.clone().unwrap();
            agent["appId"] = json!(format!("agent-{at}"));
            agent
        }));
    });
    let desk = desk_for(many, Arc::default());
    desk.runtime.start();
    desk.serve();
    let agent = desk.joined("agent-0");
    let first = open_ladder(&desk, &agent);
    let second = open_ladder(&desk, &agent).refusal();
    assert_eq!(second.code, ErrorCode::LimitExceeded);
    assert_eq!(second.details["reason"], "approvalPending");
    call(&desk, &agent, "find_apps", &json!({})).ok();
    for at in 1..most {
        let agent = desk.joined(&format!("agent-{at}"));
        assert!(open_ladder(&desk, &agent).is_waiting(), "{at}");
    }
    let last = desk.joined("assistant");
    assert_eq!(reason(&open_ladder(&desk, &last)), "approvalPending");
    let (id, _) = desk.approver.shown().remove(0);
    desk.runtime.answer_approval(&id, ApprovalAnswer::Denied);
    assert_eq!(reason(&first), "denied");
    assert!(open_ladder(&desk, &last).is_waiting());
}

#[test]
fn an_agents_own_calls_wait_as_its_tools_do() {
    let desk = desk();
    let (agent, blotter) = (desk.joined("assistant"), desk.open("blotter"));
    desk.host.take();
    let notify = json!({ "notification": { "title": "Hello", "body": "There" } });
    let window = json!({ "instanceId": blotter.as_str() });
    let mut to = window.clone();
    to["position"] = json!({ "x": 5, "y": 5 });
    let calls = [
        (Command::LaunchApp, json!({ "appId": "ladder" }), "open_app"),
        (Command::MoveWindow, to, "arrange_windows"),
        (Command::CloseWindow, window, "arrange_windows"),
        (
            Command::SaveWorkspace,
            json!({ "name": "mine" }),
            "save_workspace",
        ),
        (Command::CreateNotification, notify, "notify"),
    ];
    for (command, args, tool) in calls {
        let asked = desk.call(&agent, command, &args);
        assert!(asked.is_waiting(), "{command:?}");
        answer(&desk, ApprovalAnswer::AllowedOnce);
        desk.serve();
        desk.wait(Duration::from_secs(1));
        let id = asked.ok().is_string();
        assert_eq!(id, tool == "notify", "the answer any app gets");
        assert_eq!(uses(&desk).pop(), Some((tool.to_owned(), None)));
    }
    let own = json!({ "instanceId": agent.as_str(), "position": { "x": 5, "y": 5 } });
    desk.call(&agent, Command::MoveWindow, &own).ok();
    assert!(!is_asked(&desk), "its own window");
}

#[test]
fn a_program_is_not_asked_about_what_it_may_not_call() {
    let desk = desk();
    let blotter = desk.open("blotter");
    let program = Caller::Bridge(join_bridge(&desk));
    let close = json!({ "instanceId": blotter.as_str() });
    let refused = desk
        .call_as(&program, Command::CloseWindow, &close)
        .refusal();
    assert_eq!(refused.code, ErrorCode::PermissionDenied);
    assert!(!is_asked(&desk));
    let input = json!({ "instanceId": blotter.as_str(), "action": "close" });
    let args = json!({ "name": "arrange_windows", "input": input });
    let asked = desk.call_as(&program, Command::CallTool, &args);
    assert_eq!(
        shown(&desk).1.wants,
        "prices wants to close a window of Blotter"
    );
    answer(&desk, ApprovalAnswer::AllowedOnce);
    asked.ok();
    assert!(desk.host.take().contains(&Request::Close(blotter)));
}

#[test]
fn the_window_says_what_each_tool_does() {
    let desk = signed_in();
    let (agent, chart) = (desk.joined("assistant"), desk.joined("chart"));
    join_red(&desk, &agent);
    let arrange = |action: &str| {
        json!({ "instanceId": chart.as_str(), "action": action,
        "x": 1, "y": 1, "width": 300, "height": 300 })
    };
    let wants = [
        "share data with the apps on Channel 1",
        "handle",
        "move a window of Chart",
        "change the size of a window of Chart",
        "bring a window of Chart to the front",
        "close a window of Chart",
        "show you a notification",
    ];
    let raise = json!({ "intent": "ViewChart", "appId": "ladder", "context": instrument() });
    let inputs = [
        ("share_context", json!({ "context": instrument() })),
        ("raise_intent", raise),
        ("arrange_windows", arrange("move")),
        ("arrange_windows", arrange("resize")),
        ("arrange_windows", arrange("focus")),
        ("arrange_windows", arrange("close")),
        ("notify", json!({ "title": "Hi", "body": "There" })),
    ];
    for ((tool, input), wants) in inputs.iter().zip(wants) {
        let asked = call(&desk, &agent, tool, input);
        assert!(asked.is_waiting(), "{input}: {asked:?}");
        let wants = match wants {
            "handle" => "assistant wants Price Ladder to handle ViewChart".to_owned(),
            wants => format!("assistant wants to {wants}"),
        };
        assert_eq!(shown(&desk).1.wants, wants);
        answer(&desk, ApprovalAnswer::Denied);
        assert_eq!(reason(&asked), "denied");
    }
}

#[test]
fn the_window_says_whether_a_workspace_is_new() {
    let desk = signed_in();
    let agent = desk.joined("assistant");
    let save = "assistant wants to save your windows as the workspace “mine”";
    let saved = call(&desk, &agent, "save_workspace", &json!({ "name": "mine" }));
    assert_eq!(shown(&desk).1.wants, save);
    answer(&desk, ApprovalAnswer::AllowedOnce);
    desk.wait(Duration::from_secs(1));
    saved.ok();
    let again = format!("{save}, in place of the one you have");
    let restore = "assistant wants to close your windows and open the workspace “mine”";
    for (tool, wants) in [
        ("save_workspace", again.as_str()),
        ("restore_workspace", restore),
    ] {
        call(&desk, &agent, tool, &json!({ "name": "mine" }));
        assert_eq!(shown(&desk).1.wants, wants);
        answer(&desk, ApprovalAnswer::Denied);
    }
}

#[test]
fn what_names_nothing_on_the_desk_is_refused_without_asking() {
    let desk = desk();
    let agent = desk.joined("assistant");
    let nowhere =
        json!({ "instanceId": agent.as_str().replace(['0', '1'], "f"), "action": "close" });
    let cases = [
        ("open_app", json!({ "appId": "nothing" })),
        (
            "raise_intent",
            json!({ "intent": "Nothing", "context": instrument() }),
        ),
        (
            "share_context",
            json!({ "channelId": "acme.nothing", "context": instrument() }),
        ),
        ("restore_workspace", json!({ "name": "nothing" })),
        ("arrange_windows", nowhere),
    ];
    for (tool, input) in cases {
        call(&desk, &agent, tool, &input).refusal();
        assert!(!is_asked(&desk), "{tool}");
    }
}

#[test]
fn an_intent_of_several_apps_goes_to_the_one_the_agent_names() {
    let desk = desk();
    let agent = desk.joined("assistant");
    let mut raise = json!({ "intent": "ViewChart", "context": instrument() });
    let choices = call(&desk, &agent, "raise_intent", &raise).ok();
    let ids: Vec<_> = choices["apps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|it| &it["appId"])
        .collect();
    assert_eq!(ids, ["chart", "ladder"]);
    assert!(!is_asked(&desk));
    raise["appId"] = json!("ladder");
    desk.host.take();
    assert!(call(&desk, &agent, "raise_intent", &raise).is_waiting());
    answer(&desk, ApprovalAnswer::AllowedOnce);
    assert!(opens(&desk, "ladder"));
}

/// The user may save one under the same name meanwhile, which only a question of its own replaces.
#[test]
fn a_workspace_that_an_agent_saved_is_replaced_only_as_the_user_allows() {
    let desk = signed_in();
    let agent = desk.joined("assistant");
    let save = || call(&desk, &agent, "save_workspace", &json!({ "name": "mine" }));
    let first = save();
    assert_eq!(shown(&desk).1.lasting, None);
    saved(&desk, &desk.joined("dock"), "mine");
    answer(&desk, ApprovalAnswer::AllowedOnce);
    assert_eq!(reason(&first), "needsApproval");

    let again = save();
    let text = shown(&desk).1;
    assert!(text.wants.ends_with("in place of the one you have"));
    assert!(text.lasting.is_some());
    answer(&desk, ApprovalAnswer::AllowedUntilSignOut);
    let last = save();
    desk.wait(SAVED);
    again.ok();
    last.ok();
}

#[test]
fn a_record_never_holds_the_name_that_an_agent_gave() {
    let desk = signed_in();
    let agent = desk.joined("assistant");
    for (tool, named) in [
        ("restore_workspace", json!({ "name": "Smith sells" })),
        ("open_app", json!({ "appId": "smith" })),
    ] {
        assert!(!call(&desk, &agent, tool, &named).is_waiting());
    }
    for used in records(&desk, AuditType::AgentCalled) {
        assert_eq!(used.code, Some(ErrorCode::NotFound));
        let reason = used.reason.unwrap().to_lowercase();
        assert!(!reason.contains("smith"), "{reason}");
    }
}
