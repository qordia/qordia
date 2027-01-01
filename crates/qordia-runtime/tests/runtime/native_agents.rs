//! Agents and native apps: the user approves each use, whichever way the agent asks, and sees which
//! program it is and what that is given.

use qordia_core::InstanceId;
use qordia_permissions::Command;
use qordia_runtime::Became;
use qordia_types::ErrorCode;
use qordia_types::audit_event_v1::ApprovalAnswer;
use serde_json::json;

use crate::agent_tools::call;
use crate::agents::{instrument, listed, sent_to};
use crate::approvals::{answer, is_asked, push_doers, shown};
use crate::layouts;
use crate::native_fdc3::{join, push_natives, raise};
use crate::natives::{RISK, becomes, begun, begun_with, open, signed_in_to};
use crate::support::Desk;

/// A desk with native apps and an agent that may do everything, where alice has signed in.
fn desk() -> (Desk, InstanceId) {
    let (desk, _) = signed_in_to(|manifest| {
        push_natives(manifest);
        // The desk with agents has a web app of this id.
        listed(manifest, "risk")["appId"] = json!("risk-desk");
        push_doers(manifest);
    });
    desk.processes.open();
    let agent = desk.joined("assistant");
    desk.processes.asked();
    sent_to(&desk, &agent);
    (desk, agent)
}

/// What the approval that shows is about, each with its label.
fn about(desk: &Desk) -> Vec<(String, String)> {
    let (_, text) = shown(desk);
    assert_eq!(text.lasting, None, "it is allowed once only");
    let mut about = text.about;
    about.extend(text.written.into_iter().flat_map(|it| it.fields));
    about
}

fn rows<const N: usize>(rows: [(&str, &str); N]) -> Vec<(String, String)> {
    let rows = rows.map(|(label, value)| (label.to_owned(), value.to_owned()));
    rows.into()
}

#[test]
fn the_user_is_asked_each_time_an_agent_starts_a_native_app() {
    let (desk, agent) = desk();
    let charts = json!({ "appId": "charts" });
    let with = json!({ "appId": "charts", "context": instrument() });
    let raised = json!({ "appId": "charts", "intent": "ViewCharts", "context": instrument() });
    let ways: [(&dyn Fn(), bool); 5] = [
        (&|| drop(open(&desk, &agent, "charts")), false),
        (&|| drop(call(&desk, &agent, "open_app", &charts)), false),
        (&|| drop(call(&desk, &agent, "open_app", &with)), true),
        (&|| drop(call(&desk, &agent, "raise_intent", &raised)), true),
        (
            &|| raise(&desk, &agent, "ViewCharts", "charts", &instrument()),
            true,
        ),
    ];
    for (asks, fills) in ways {
        asks();
        let mut expected = rows([
            ("Agent", "assistant (assistant)"),
            ("App", "CHARTS (charts)"),
        ]);
        if fills {
            expected.extend(rows([("Type of data", "fdc3.instrument")]));
        }
        expected.extend(rows([("Program", RISK)]));
        if fills {
            expected.extend(rows([("--symbol={id.ticker}", "--symbol=AAPL")]));
        }
        assert_eq!(about(&desk), expected);
        assert_eq!(desk.processes.asked(), [], "nobody has allowed it");
        // Its window does not offer that, so it counts for no.
        answer(&desk, ApprovalAnswer::AllowedUntilSignOut);
        assert_eq!(desk.processes.asked(), []);

        asks();
        answer(&desk, ApprovalAnswer::AllowedOnce);
        let (instance, arguments) = begun_with(&desk);
        let filled = arguments.contains(&"--symbol=AAPL".to_owned());
        assert_eq!(filled, fills);
        becomes(&desk, &instance, Became::Started(RISK.to_owned()));
    }
    drop(open(&desk, &agent, "charts"));
    assert!(is_asked(&desk), "what was allowed covers no more");
    let records = serde_json::to_string(&desk.audited.records()).unwrap();
    assert!(!records.contains("AAPL"), "records name no argument");
}

#[test]
fn an_agent_hears_that_a_native_app_has_opened_once_its_program_runs() {
    let (desk, agent) = desk();
    let opened = call(&desk, &agent, "open_app", &json!({ "appId": "charts" }));
    answer(&desk, ApprovalAnswer::AllowedOnce);
    let charts = begun(&desk);
    assert!(opened.is_waiting(), "it does not run yet");
    becomes(&desk, &charts, Became::Started(RISK.to_owned()));
    let expected = json!({ "appId": "charts", "instanceId": charts.as_str() });
    assert_eq!(opened.ok(), json!({ "appIdentifier": expected }));
}

#[test]
fn an_agent_raises_an_intent_at_a_connected_program_once_the_user_allows_it_each_time() {
    let (desk, agent) = desk();
    let raised = || raise(&desk, &agent, "ViewRisk", "risk-desk", &instrument());
    raised();
    let expected = rows([
        ("Agent", "assistant (assistant)"),
        ("App", "RISK (risk-desk)"),
        ("Type of data", "fdc3.instrument"),
        ("Program", RISK),
        ("id.ticker", "AAPL"),
    ]);
    assert_eq!(about(&desk), expected);
    answer(&desk, ApprovalAnswer::AllowedOnce);
    let risk = begun(&desk);
    becomes(&desk, &risk, Became::Started(RISK.to_owned()));
    join(&desk, "risk-desk", &risk);
    raised();
    assert_eq!(about(&desk), expected, "also where it runs already");
}

#[test]
fn what_an_argument_may_not_hold_goes_back_to_the_agent_and_the_user_is_not_asked() {
    let (desk, agent) = desk();
    for (ticker, reason) in [
        ("a\nb".to_owned(), "unfilled"),
        ("x".repeat(200), "notShown"),
    ] {
        let context = layouts::instrument(&ticker);
        let with = json!({ "appId": "charts", "context": context });
        let refused = call(&desk, &agent, "open_app", &with).refusal();
        assert_eq!(refused.code, ErrorCode::PermissionDenied);
        assert_eq!(refused.details["reason"], reason);
        assert!(!refused.message.contains(&ticker), "{}", refused.message);

        raise(&desk, &agent, "ViewCharts", "charts", &context);
        let answered = sent_to(&desk, &agent);
        assert_eq!(answered, [json!({ "error": "ResolverUnavailable" })]);
    }
    assert!(!is_asked(&desk));
    assert_eq!(desk.processes.asked(), []);
}

#[test]
fn an_agent_hears_of_the_native_apps_that_it_may_ask_for() {
    let (desk, agent) = desk();
    let apps = desk.call(&agent, Command::ListApps, &json!({})).ok();
    let found = call(
        &desk,
        &agent,
        "find_apps",
        &json!({ "intent": "ViewCharts" }),
    )
    .ok();
    for apps in [apps, found] {
        assert!(apps.to_string().contains("charts"), "{apps}");
    }
}
