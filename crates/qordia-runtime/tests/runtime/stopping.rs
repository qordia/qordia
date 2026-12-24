//! Stopping an agent from the tray, and what the tray says of the agents.

use qordia_core::Limit;
use qordia_types::audit_event_v1::{ApprovalAnswer, AuditType};
use qordia_windows::AgentText;
use qordia_windows::fakes::Request;
use serde_json::json;

use crate::agent_tools::call;
use crate::agents::records;
use crate::approvals::{answer, desk, open_ladder, shown, signed_in};
use crate::bridge::{AS_APP, joined as join_bridge};
use crate::support::{Desk, app, sign_in, sign_out};

/// What the tray says of the agents, once it was told.
fn tray(desk: &Desk) -> Vec<AgentText> {
    desk.runtime.tick();
    let agents = desk.host.text().unwrap().agents;
    agents.map(|it| it.agents).unwrap_or_default()
}

#[test]
fn a_stopped_agent_is_off_the_desk_until_it_ends() {
    let desk = signed_in();
    let agent = desk.joined("assistant");
    let program = join_bridge(&desk);
    desk.host.take();
    open_ladder(&desk, &agent);
    answer(&desk, ApprovalAnswer::AllowedUntilSignOut);
    desk.serve();

    desk.runtime.stop_agent(&app("assistant"));
    assert!(desk.host.take().contains(&Request::Close(agent)));
    desk.runtime.stop_agent(&app("prices"));
    let [(ended, _)] = <[_; 1]>::try_from(desk.bridge.take_ended()).unwrap();
    assert_eq!(ended, program);
    let stopped = |desk: &Desk| {
        desk.runtime.launch_app(&app("assistant")).unwrap_err();
        desk.runtime
            .bridge_join(&app("prices"), AS_APP, |_| {})
            .unwrap_err();
    };
    stopped(&desk);
    sign_out(&desk);
    sign_in(&desk);
    desk.serve();
    stopped(&desk);
    desk.runtime.stop_agent(&app("assistant"));
    let interrupted = records(&desk, AuditType::AgentInterrupted).into_iter();
    let ids: Vec<_> = interrupted.map(|it| it.app.unwrap().id).collect();
    assert_eq!(ids, ["assistant", "prices"], "once each");
    assert!(desk.runtime.launch_app(&app("ladder")).is_ok());
}

#[test]
fn only_an_agent_is_stopped() {
    let desk = desk();
    desk.open("blotter");
    desk.runtime.stop_agent(&app("blotter"));
    desk.runtime.stop_agent(&app("nothing"));
    assert!(desk.runtime.launch_app(&app("blotter")).is_ok());
    assert_eq!(records(&desk, AuditType::AgentInterrupted), []);
}

#[test]
fn the_tray_lists_the_agents_with_what_they_did_last() {
    let desk = desk();
    assert_eq!(tray(&desk), [], "none is on the desk");
    let agent = desk.joined("assistant");
    let [idle] = <[_; 1]>::try_from(tray(&desk)).unwrap();
    assert_eq!((idle.title.as_str(), idle.did.len()), ("assistant", 0));
    assert_eq!(idle.stop.as_deref(), Some("Stop assistant"));

    for _ in 0..Limit::AgentActionsShown.max() {
        call(&desk, &agent, "find_apps", &json!({})).ok();
    }
    open_ladder(&desk, &agent);
    let texts = |desk: &Desk| -> Vec<String> {
        let did = tray(desk).remove(0).did.into_iter();
        did.map(|did| did.text).collect()
    };
    let looked = "find_apps: allowed";
    assert_eq!(texts(&desk), [looked; 3], "it waits, so it did nothing yet");
    shown(&desk);
    answer(&desk, ApprovalAnswer::Denied);
    assert_eq!(texts(&desk), ["open_app: refused", looked, looked]);

    desk.runtime.stop_agent(&app("assistant"));
    let [stopped] = <[_; 1]>::try_from(tray(&desk)).unwrap();
    assert_eq!(stopped.title, "assistant (stopped)");
    assert_eq!(stopped.stop, None);
    assert_eq!(stopped.did.len(), 3);
}

#[test]
fn the_next_user_does_not_see_what_agents_did_for_the_last() {
    let desk = signed_in();
    let agent = desk.joined("assistant");
    desk.host.take();
    call(&desk, &agent, "find_apps", &json!({})).ok();
    open_ladder(&desk, &agent);
    assert_eq!(tray(&desk).remove(0).did.len(), 1);
    sign_out(&desk);
    sign_in(&desk);
    desk.serve();
    desk.joined("assistant");
    assert_eq!(tray(&desk).remove(0).did, []);
}
