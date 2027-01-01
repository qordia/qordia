//! What a use of a tool would do, and the approvals that wait for a person's answer.

use qordia_agents::{Act, Approvals, Asked, Refusal, Waiting, Wish};
use qordia_core::{AppId, ApprovalId, InstanceId, Limit, Timestamp};
use qordia_permissions::Command;
use qordia_types::agent_tool_v1::ArrangeWindowsAction;
use serde_json::{Value, json};

use crate::support::{grant, request, to};

fn app(id: &str) -> AppId {
    AppId::parse(id).unwrap()
}

fn id(raw: &str) -> ApprovalId {
    ApprovalId::parse(raw).unwrap()
}

fn wish(agent: &str, tool: &str, act: Act) -> Wish {
    Wish {
        agent: app(agent),
        tool: Some(tool.to_owned()),
        act,
    }
}

fn waits(approvals: &Approvals<()>, id: &ApprovalId) -> bool {
    approvals.waiting().iter().any(|it| it.id == *id)
}

/// The approval that lets `wish` go ahead without asking.
fn allowed(approvals: &Approvals<()>, wish: &Wish) -> Option<ApprovalId> {
    approvals.before_asking(wish, true, true).unwrap()
}

/// Opening `target`, which is not native.
fn opening(target: &str) -> Act {
    let app = target.to_owned();
    Act::Open { app, native: None }
}

fn opens(agent: &str, target: &str) -> Wish {
    wish(agent, "open_app", opening(target))
}

fn waiting(approval: &str, wish: Wish) -> Waiting<()> {
    Waiting {
        id: id(approval),
        wish,
        lasting: true,
        since: Timestamp::from_millis(0),
        held: (),
    }
}

#[test]
fn a_command_that_a_tool_covers_says_what_it_does() {
    let grant = grant(&[]);
    let does = |command, args: Value| grant.act_of_command(command, &args);
    let arranges = |how| {
        let window = "w1".to_owned();
        Ok(Act::Arrange { how, window })
    };
    let window = json!({ "instanceId": "w1" });
    for (command, how) in [
        (Command::MoveWindow, ArrangeWindowsAction::Move),
        (Command::ResizeWindow, ArrangeWindowsAction::Resize),
        (Command::FocusWindow, ArrangeWindowsAction::Focus),
        (Command::CloseWindow, ArrangeWindowsAction::Close),
    ] {
        assert_eq!(does(command, window.clone()), arranges(how));
    }
    let named = json!({ "name": "Morning" });
    let morning = || "Morning".to_owned();
    assert_eq!(
        does(Command::SaveWorkspace, named.clone()),
        Ok(Act::Save(morning()))
    );
    assert_eq!(
        does(Command::RestoreWorkspace, named),
        Ok(Act::Restore(morning()))
    );
    let chart = Ok(opening("chart"));
    assert_eq!(does(Command::LaunchApp, json!({ "appId": "chart" })), chart);
    assert_eq!(does(Command::LaunchApp, json!({})), Ok(opening("")));
}

/// Whatever the rules call a tool has an act, so that a person can be asked about it.
#[test]
fn every_command_and_request_that_is_a_tools_has_an_act() {
    let grant = grant(&[]);
    let me = InstanceId::parse("me").unwrap();
    let other = json!({ "instanceId": "w1" });
    for &command in Command::ALL {
        if let Asked::Tool(tool) = grant.command(command, &other, &me, false) {
            let act = grant.act_of_command(command, &other);
            assert!(act.is_ok() || tool.name == "raise_intent", "{command:?}");
        }
    }
    let context = json!({ "type": "fdc3.instrument" });
    let channel = "fdc3.channel.1".to_owned();
    let on = json!({ "channelId": channel, "contextType": null });
    let app_of = json!({ "app": { "appId": "prices" } });
    for (kind, payload, act) in [
        ("getCurrentContext", on.clone(), Act::Read(channel.clone())),
        (
            "addContextListener",
            on.clone(),
            Act::Listen(Some(channel.clone())),
        ),
        ("clearContext", on, Act::Clear(channel.clone())),
        (
            "broadcast",
            json!({ "channelId": channel, "context": context }),
            Act::Share(channel),
        ),
        ("open", app_of.clone(), opening("prices")),
        ("getAppMetadata", app_of, Act::FindApps),
    ] {
        let request = request(kind, &payload);
        assert!(
            matches!(grant.request(&request, None), Asked::Tool(_)),
            "{kind}"
        );
        assert_eq!(grant.act_of_request(&request, None), Ok(act), "{kind}");
    }
}

#[test]
fn a_raise_says_where_it_goes() {
    let payload = json!({ "intent": "ViewPrice", "context": { "type": "t" } });
    let (grant, raise) = (grant(&[]), request("raiseIntent", &payload));
    let prices = app("prices");
    let intent = "ViewPrice".to_owned();
    let raises = Act::Raise {
        app: prices.clone(),
        intent,
        native: None,
    };
    let goes = grant.act_of_request(&raise, Some(to(&prices, "ViewPrice", false)));
    assert_eq!(goes, Ok(raises));
    let choice = grant.act_of_request(&raise, None);
    assert_eq!(choice, Ok(Act::FindApps), "it says which apps there are");
}

#[test]
fn what_is_allowed_once_only_covers_nothing_more() {
    let sheet = grant(&[]).act_of_command(Command::LaunchApp, &json!({ "appId": "excel" }));
    let mut approvals = Approvals::default();
    for act in [sheet.unwrap(), Act::Save("Morning".to_owned())] {
        let wish = wish("one", "open_app", act);
        approvals.stand(wish.clone(), id("a1"));
        assert_eq!(allowed(&approvals, &wish), None, "{wish:?}");
    }
}

#[test]
fn one_approval_waits_for_each_agent_and_a_few_on_the_desk() {
    let mut approvals = Approvals::default();
    let most = Limit::PendingApprovals.max();
    for n in 0..most {
        let agent = format!("agent{n}");
        assert_eq!(approvals.check_room(&app(&agent)), Ok(()));
        approvals.wait(waiting(&format!("a{n}"), opens(&agent, "chart")));
        let again = approvals.check_room(&app(&agent));
        assert_eq!(again, Err(Refusal::ApprovalPending));
    }
    assert_eq!(
        approvals.check_room(&app("late")),
        Err(Refusal::ApprovalPending)
    );
    let taken = approvals.take(&id("a0")).unwrap();
    assert_eq!(taken.wish.agent, app("agent0"));
    assert!(approvals.take(&id("a0")).is_none(), "each is answered once");
    assert_eq!(approvals.check_room(&app("late")), Ok(()));
    let of = approvals.take_those(|waiting| waiting.wish.agent == app("agent1"));
    assert_eq!(of.len(), 1);
    assert!(!waits(&approvals, &id("a1")) && waits(&approvals, &id("a2")));
}

#[test]
fn what_the_user_allowed_covers_the_same_agent_tool_and_target_only() {
    let mut approvals = Approvals::<()>::default();
    let moves = |window: &str| {
        let how = ArrangeWindowsAction::Move;
        let window = window.to_owned();
        wish("one", "arrange_windows", Act::Arrange { how, window })
    };
    approvals.stand(opens("one", "chart"), id("a1"));
    approvals.stand(moves("w1"), id("a2"));
    assert_eq!(allowed(&approvals, &opens("one", "chart")), Some(id("a1")));
    assert_eq!(allowed(&approvals, &opens("one", "news")), None);
    assert_eq!(allowed(&approvals, &opens("two", "chart")), None);
    let raises = wish("one", "raise_intent", opening("chart"));
    assert_eq!(allowed(&approvals, &raises), None);
    assert_eq!(allowed(&approvals, &moves("w2")), Some(id("a2")));
    let posts = |tool: &str| {
        let (endpoint, tool) = ("notes".to_owned(), tool.to_owned());
        wish("one", "notes__post", Act::Outside { endpoint, tool })
    };
    approvals.stand(posts("post"), id("a4"));
    assert_eq!(allowed(&approvals, &posts("post")), Some(id("a4")));
    assert_eq!(allowed(&approvals, &posts("delete")), None);
    approvals.stand(opens("two", "chart"), id("a3"));
    approvals.forget(Some(&app("one")));
    assert_eq!(allowed(&approvals, &opens("one", "chart")), None);
    assert_eq!(allowed(&approvals, &opens("two", "chart")), Some(id("a3")));
    approvals.forget(None);
    assert_eq!(allowed(&approvals, &opens("two", "chart")), None);
}

#[test]
fn past_the_most_the_oldest_that_the_user_allowed_goes() {
    let mut approvals = Approvals::<()>::default();
    let most = Limit::StandingGrants.max();
    for n in 0..=most {
        approvals.stand(opens("one", &n.to_string()), id("a"));
    }
    assert!(allowed(&approvals, &opens("one", "0")).is_none());
    assert!(allowed(&approvals, &opens("one", "1")).is_some());
    assert!(allowed(&approvals, &opens("one", &most.to_string())).is_some());
}

#[test]
fn what_the_user_allowed_holds_while_they_are_here_and_policy_lets_it_last() {
    let mut approvals = Approvals::<()>::default();
    let chart = opens("one", "chart");
    approvals.stand(chart.clone(), id("a1"));
    assert_eq!(approvals.before_asking(&chart, false, true), Ok(None));
    let away = approvals.before_asking(&chart, true, false);
    assert_eq!(away, Err(Refusal::SessionEnded));
    approvals.wait(waiting("a2", opens("one", "news")));
    assert_eq!(allowed(&approvals, &chart), Some(id("a1")));
    let news = approvals.before_asking(&opens("one", "news"), true, true);
    assert_eq!(news, Err(Refusal::ApprovalPending));
}
