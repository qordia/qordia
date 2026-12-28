//! The permission checks and the access of apps and modules.

use super::*;
use crate::command::Grant;
use qordia_types::manifest_v1::Allowance;
use url::Url;

fn app(url: &str, permissions: &str) -> App {
    parsed(&format!(
        r#"{{"appId": "Chart.App", "title": "Chart", "type": "web",
            "details": {{"url": "{url}"}}, "permissions": [{permissions}]}}"#
    ))
}

/// The app of the manifest `record`, in a desk of its own.
fn parsed(record: &str) -> App {
    let text = format!(r#"{{"platform": {{"id": "d", "name": "D"}}, "apps": [{record}]}}"#);
    let location = Url::parse("file:///desk/qordia.json").unwrap();
    let manifest = qordia_manifest::parse(text.as_bytes(), &location).unwrap();
    manifest.apps()[0].clone()
}

#[test]
fn an_app_without_permissions_gets_fdc3_and_its_own_windows() {
    let access = decide((&app("chart/index.html", "")).into()).unwrap();
    assert_eq!(access.key.as_str(), "chart-app");
    assert_eq!(access.origin, Origin::Local);
    for (command, allowed) in [
        (Command::Fdc3Connect, true),
        (Command::MoveWindow, true),
        (Command::GetToken, true),
        (Command::LaunchApp, false),
        (Command::SignOut, false),
        (Command::SignIn, false),
        (Command::ShowWindow, false),
        (Command::PlaceWindow, false),
        (Command::SettleWindow, false),
        (Command::ListMonitors, false),
        (Command::ReserveEdge, false),
        (Command::GetSession, false),
        (Command::CurrentModule, true),
    ] {
        assert_eq!(access.commands.contains(&command), allowed, "{command:?}");
    }
}

#[test]
fn a_remote_app_is_bound_to_its_own_origin() {
    let url = "https://charts.acme.example:8443/app/?x=1";
    let access = decide((&app(url, r#""apps.launch""#)).into()).unwrap();
    let origin = Url::parse("https://charts.acme.example:8443")
        .unwrap()
        .origin();
    assert_eq!(access.origin, Origin::Remote(origin));
    assert!(access.commands.contains(&Command::LaunchApp));
    let default_port = decide((&app("https://charts.acme.example/", "")).into()).unwrap();
    let origin = Url::parse("https://charts.acme.example").unwrap().origin();
    assert_eq!(default_port.origin, Origin::Remote(origin));
}

#[test]
fn an_app_that_runs_outside_the_desk_has_no_window_to_call_from() {
    let prices =
        parsed(r#"{"appId": "prices", "title": "Prices", "type": "other", "details": {}}"#);
    assert_eq!(decide((&prices).into()), None);
}

#[test]
fn a_denied_command_names_the_permission_it_needs() {
    let chart = app("chart/index.html", "");
    let denied = check_command((&chart).into(), Command::LaunchApp).unwrap_err();
    assert_eq!(
        denied.to_string(),
        "app `Chart.App` needs the `apps.launch` permission in the desk's manifest"
    );
    assert_eq!(denied.code(), ErrorCode::PermissionDenied);
    let for_modules = check_command((&chart).into(), Command::AnswerChoice).unwrap_err();
    assert_eq!(
        for_modules.to_string(),
        "`answer_choice` is for modules, not apps"
    );
    let for_modules = check_command((&chart).into(), Command::SignIn).unwrap_err();
    assert_eq!(
        for_modules.to_string(),
        "`sign_in` is for modules, not apps"
    );
}

#[test]
fn only_an_agent_has_tools() {
    let record = |section: &str| {
        parsed(&format!(
            r#"{{"appId": "assistant", "title": "Assistant", "type": "web",
                "details": {{"url": "a/index.html"}}{section}}}"#
        ))
    };
    let agent = record(r#", "agent": {"tools": ["get_context"]}"#);
    let app = record("");
    let theirs = [
        Command::ListTools,
        Command::CallTool,
        Command::CancelTool,
        Command::ListEndpoints,
        Command::GatewayWrite,
        Command::GatewaySend,
        Command::GatewayRead,
    ];
    // A new command that has no grant of its own is one of theirs too.
    let granted = Command::ALL
        .iter()
        .filter(|it| matches!(it.grant(), Grant::Agents));
    assert_eq!(
        granted.collect::<BTreeSet<_>>(),
        theirs.iter().collect::<BTreeSet<_>>()
    );
    for command in theirs {
        assert_eq!(check_command((&agent).into(), command), Ok(()));
        let refused = check_command((&app).into(), command);
        assert_eq!(refused, Err(Denied::AgentsOnly(command)));
        assert_eq!(check_bridge(command), Ok(()));
    }
}

#[test]
fn an_app_manages_its_own_windows_and_others_only_with_permission() {
    let (own, other) = (
        AppId::parse("Chart.App").unwrap(),
        AppId::parse("news").unwrap(),
    );
    let chart = app("chart/index.html", r#""apps.launch""#);
    let chart = Principal::App(&chart);
    assert_eq!(check_window(chart, &own), Ok(()));
    let needs = Permission::WindowsManage;
    let denied = Denied::Permission {
        app: own.clone(),
        needs,
    };
    assert_eq!(check_window(chart, &other), Err(denied));
    let dock = app("chart/index.html", r#""windows.manage""#);
    assert_eq!(check_window((&dock).into(), &other), Ok(()));
}

#[test]
fn neither_an_app_nor_policy_loosens_the_other() {
    let mut chart = app("chart/index.html", "");
    chart.protection.print = Allowance::Block;
    let policy = Protection {
        capture: Allowance::Block,
        ..Protection::default()
    };
    let both = Protection {
        print: Allowance::Block,
        ..policy
    };
    assert_eq!(protection((&chart).into(), policy), both);
}

#[test]
fn the_sign_in_page_gets_the_session_calls_and_its_strings_only() {
    let session = [
        Command::GetSession,
        Command::GetStrings,
        Command::SignIn,
        Command::CancelSignIn,
        Command::SignOut,
    ];
    assert_eq!(sign_in_commands(), BTreeSet::from(session));
    let refused = check_sign_in(Command::ListApps).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "the sign-in page cannot call `list_apps`"
    );
}

#[test]
fn a_program_on_the_bridge_calls_no_window_command() {
    assert_eq!(check_bridge(Command::SetState), Ok(()));
    assert_eq!(check_bridge(Command::Fdc3ChooseIntent), Ok(()));
    let refused = check_bridge(Command::MoveWindow).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "`move_window` cannot be called over the local bridge"
    );
    assert_eq!(refused.code(), ErrorCode::PermissionDenied);
    assert_eq!(
        check_bridge(Command::Fdc3Connect),
        Err(Denied::NotOverBridge(Command::Fdc3Connect))
    );
}
