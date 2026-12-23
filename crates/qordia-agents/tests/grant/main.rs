//! What agents may do, from whole manifests.
#![cfg(test)]

mod given;
mod support;

use std::collections::BTreeSet;
use std::sync::Arc;

use proptest::prelude::*;
use proptest::sample::subsequence;
use qordia_agents::{Asked, Catalogue, Grant, Refusal};
use qordia_core::{AppId, Classify, ErrorCode, Limit};
use qordia_fdc3::Operation;
use qordia_permissions::Command;
use qordia_types::fdc3_contexts;
use serde_json::{Map, Value, json};
use support::{CHANGE, READ, desk, grant, grant_for, named, refusal, request, usable};

#[test]
fn an_app_without_an_agent_section_has_no_grant() {
    let desk = desk(&[]);
    let catalogue = Arc::new(Catalogue::new(desk.apps()));
    assert!(Grant::of(&desk.apps()[1], &catalogue).is_none());
}

#[test]
fn an_agent_uses_the_tools_it_lists_that_read() {
    let all = [&READ[..], &CHANGE[..]].concat();
    assert_eq!(usable(&grant(&all)), READ);
    assert_eq!(usable(&grant(&[])), [] as [&str; 0]);
    let none = grant(&["find_apps"]);
    let check = |grant: &Grant, name: &str| match grant.call(name, &Map::new()) {
        Asked::Tool(tool) => refusal(grant, tool, 0),
        _ => Some(Refusal::NotForAgents),
    };
    assert_eq!(check(&none, "find_apps"), None);
    assert_eq!(check(&none, "get_context"), Some(Refusal::NotListed));
    assert_eq!(check(&none, "format_disk"), Some(Refusal::NotForAgents));
    let lists_all = grant(&all);
    for name in CHANGE {
        assert_eq!(check(&none, name), Some(Refusal::NotListed), "{name}");
        assert_eq!(
            check(&lists_all, name),
            Some(Refusal::NeedsApproval),
            "{name}"
        );
    }
}

#[test]
fn only_a_few_of_an_agents_intents_wait_for_a_result() {
    let grant = grant(&READ);
    let most = Limit::AgentIntentsWaiting.max();
    let check = |name, waiting| match grant.call(name, &Map::new()) {
        Asked::Tool(tool) => refusal(&grant, tool, waiting),
        asked => panic!("{asked:?}"),
    };
    assert_eq!(check("prices__GetPrice", most - 1), None);
    assert_eq!(
        check("prices__GetPrice", most),
        Some(Refusal::TooManyWaiting)
    );
    assert_eq!(check("get_context", most), None, "it raises none");
}

#[test]
fn an_intent_of_an_app_the_users_roles_leave_out_is_no_tool() {
    let desk = desk(&["find_apps", "risk__GetLimits"]);
    let grant = grant_for(&desk, &BTreeSet::new());
    assert_eq!(usable(&grant), ["find_apps"]);
    assert!(matches!(
        grant.call("risk__GetLimits", &Map::new()),
        Asked::Never
    ));
}

#[test]
fn a_tool_says_what_it_takes() {
    let tools = grant(&READ).tools();
    let input = |name: &str| {
        let tool = tools.iter().find(|tool| tool.name == name).unwrap();
        assert_ne!(tool.description, "");
        Value::Object(tool.input_schema.clone())
    };
    let nothing = json!({ "type": "object", "additionalProperties": false, "properties": {} });
    assert_eq!(input("list_windows"), nothing);
    let find = input("find_apps");
    assert_eq!(find["properties"]["intent"]["type"], "string");
    assert_eq!(find.get("required"), None);

    let price = input("prices__GetPrice");
    assert_eq!(price["required"], json!(["context"]));
    let [instrument, basket] = <[Value; 2]>::try_from(
        price["properties"]["context"]["anyOf"]
            .as_array()
            .unwrap()
            .clone(),
    )
    .unwrap();
    let (_, known) = fdc3_contexts::SCHEMAS
        .iter()
        .find(|(named, _)| *named == "fdc3.instrument")
        .unwrap();
    assert_eq!(instrument, serde_json::from_str::<Value>(known).unwrap());
    let custom = json!({
        "type": "object",
        "required": ["type"],
        "properties": { "type": { "const": "acme.basket" } },
    });
    assert_eq!(basket, custom);
}

#[test]
fn each_command_is_the_agents_own_business_or_a_tool_or_refused() {
    let grant = grant(&[]);
    let asks = |command: Command, others| named(grant.command(command, others)).to_owned();
    for (command, tool) in [
        (Command::ListApps, "find_apps"),
        (Command::ListWindows, "list_windows"),
        (Command::LaunchApp, "open_app"),
        (Command::Fdc3ChooseIntent, "raise_intent"),
        (Command::SaveWorkspace, "save_workspace"),
        (Command::RestoreWorkspace, "restore_workspace"),
        (Command::CreateNotification, "notify"),
    ] {
        assert_eq!(asks(command, false), tool);
        assert_eq!(asks(command, true), tool);
    }
    for command in [
        Command::CloseWindow,
        Command::FocusWindow,
        Command::MoveWindow,
        Command::ResizeWindow,
    ] {
        assert_eq!(asks(command, false), "own");
        assert_eq!(asks(command, true), "arrange_windows");
    }
    for command in [Command::GetState, Command::SetState, Command::DeleteState] {
        assert_eq!(asks(command, false), "own");
        assert_eq!(asks(command, true), "never");
    }
    for command in [
        Command::KeptCopy,
        Command::SetThemeMode,
        Command::ListWorkspaces,
        Command::DeleteWorkspace,
        Command::PublishWorkspace,
        Command::JoinChannel,
        Command::SignOut,
        Command::InspectDesk,
        Command::SetAnySetting,
    ] {
        assert_eq!(asks(command, false), "never");
    }
    for command in [Command::GetToken, Command::ListTools, Command::CallTool] {
        assert_eq!(asks(command, false), "own");
    }
}

#[test]
fn a_tool_reads_only_the_channels_that_the_agent_declares() {
    let grant = grant(&[]);
    let reads = |input: Value| {
        let asked = grant.call("get_context", input.as_object().unwrap());
        named(asked).to_owned()
    };
    for declared in ["fdc3.channel.1", "acme.orders", "acme.alerts"] {
        assert_eq!(reads(json!({ "channelId": declared })), "get_context");
    }
    assert_eq!(reads(json!({})), "get_context", "the one it is on");
    assert_eq!(reads(json!({ "channelId": "acme.other" })), "never");
}

/// Checks which tool each of `cases`, FDC3 requests and their payloads, is for an agent.
fn assert_requests(cases: impl IntoIterator<Item = (&'static str, Value, &'static str)>) {
    let grant = grant(&[]);
    for (kind, payload, expected) in cases {
        let request = request(kind, &payload);
        let asked = grant.operation(Operation::Request(&request));
        assert_eq!(named(asked), expected, "{kind} {payload}");
    }
}

#[test]
fn an_fdc3_request_that_reads_is_a_tool_on_the_channels_the_agent_declares() {
    let of =
        |channel, context_type: Value| json!({ "channelId": channel, "contextType": context_type });
    let created = |channel| json!({ "channelId": channel });
    let cleared = |channel: Value| json!({ "channelId": channel, "type": "CONTEXT_CLEARED" });
    let current = json!({ "channelId": null, "contextTypes": ["fdc3.instrument", "fdc3.order"] });
    let context = json!({ "type": "fdc3.instrument", "id": { "ticker": "AAPL" } });
    let app = json!({ "app": { "appId": "prices" } });
    let (orders, other) = ("acme.orders", "acme.other");
    let order = json!("fdc3.order");
    assert_requests([
        (
            "getCurrentContext",
            of("fdc3.channel.1", Value::Null),
            "get_context",
        ),
        (
            "getCurrentContext",
            of(orders, order.clone()),
            "get_context",
        ),
        ("getCurrentContext", of(other, Value::Null), "never"),
        (
            "addContextListener",
            of("fdc3.channel.1", Value::Null),
            "get_context",
        ),
        ("addContextListener", of(orders, order), "get_context"),
        ("addContextListener", current, "get_context"),
        ("addContextListener", of(other, Value::Null), "never"),
        ("getOrCreateChannel", created("acme.alerts"), "get_context"),
        ("getOrCreateChannel", created(other), "never"),
        ("addEventListener", cleared(Value::Null), "get_context"),
        ("addEventListener", cleared(json!(other)), "never"),
        ("findIntent", json!({ "intent": "GetPrice" }), "find_apps"),
        (
            "findIntentsByContext",
            json!({ "context": context }),
            "find_apps",
        ),
        ("findInstances", app.clone(), "find_apps"),
        ("getAppMetadata", app, "find_apps"),
    ]);
}

#[test]
fn listening_is_the_agents_own_business_where_it_may_read() {
    let grant = grant(&["get_context"]);
    let asked = |kind: &str, payload: Value| {
        let request = request(kind, &payload);
        named(grant.operation(Operation::Request(&request))).to_owned()
    };
    for (channel, expected) in [("acme.orders", "own"), ("acme.other", "never")] {
        let listens = json!({ "channelId": channel, "contextType": null });
        assert_eq!(asked("addContextListener", listens.clone()), expected);
        let cleared = json!({ "channelId": channel, "type": "CONTEXT_CLEARED" });
        assert_eq!(asked("addEventListener", cleared), expected);
        let created = json!({ "channelId": channel });
        assert_eq!(asked("getOrCreateChannel", created), expected);
    }
    let read = json!({ "channelId": "acme.orders", "contextType": null });
    assert_eq!(asked("getCurrentContext", read), "get_context");
}

#[test]
fn any_other_fdc3_request_is_the_agents_own_business_or_a_change_or_refused() {
    let context = json!({ "type": "fdc3.instrument" });
    let shared = json!({ "channelId": "acme.alerts", "context": context });
    let cleared = json!({ "channelId": "acme.other", "contextType": null });
    let app = json!({ "app": { "appId": "prices" } });
    let changed = json!({ "channelId": null, "type": "USER_CHANNEL_CHANGED" });
    let listener = json!({ "listenerUUID": "l1" });
    assert_requests([
        ("broadcast", shared, "share_context"),
        ("clearContext", cleared, "share_context"),
        ("open", app, "open_app"),
        ("getInfo", json!({}), "own"),
        ("getUserChannels", json!({}), "own"),
        ("getCurrentChannel", json!({}), "own"),
        (
            "joinUserChannel",
            json!({ "channelId": "fdc3.channel.1" }),
            "own",
        ),
        ("leaveCurrentChannel", json!({}), "own"),
        ("addEventListener", changed, "own"),
        ("contextListenerUnsubscribe", listener.clone(), "own"),
        ("eventListenerUnsubscribe", listener, "own"),
        ("close", json!({}), "own"),
        ("addIntentListener", json!({ "intent": "Ask" }), "never"),
        ("createPrivateChannel", json!({}), "never"),
        (
            "privateChannelDisconnect",
            json!({ "channelId": "c" }),
            "never",
        ),
    ]);
}

#[test]
fn a_raise_is_the_tool_that_the_app_it_goes_to_marks() {
    let grant = grant(&[]);
    let raise = |app: &str, intent| {
        let app = AppId::parse(app).unwrap();
        named(grant.operation(Operation::Raise {
            to: Some((&app, intent)),
        }))
        .to_owned()
    };
    assert_eq!(raise("prices", "GetPrice"), "prices__GetPrice");
    assert_eq!(
        raise("prices", "ViewPrice"),
        "raise_intent",
        "it is not marked"
    );
    // A module's id, which reads like the app's once in a tool's name.
    assert_eq!(raise("Prices", "GetPrice"), "raise_intent");
    let nowhere = Operation::Raise { to: None };
    assert_eq!(named(grant.operation(nowhere)), "raise_intent");
}

#[test]
fn a_refusal_says_why_and_is_an_error_apps_know() {
    for (refusal, code, reason) in [
        (
            Refusal::NotForAgents,
            ErrorCode::PermissionDenied,
            "notForAgents",
        ),
        (Refusal::NotListed, ErrorCode::PermissionDenied, "notListed"),
        (
            Refusal::NeedsApproval,
            ErrorCode::PermissionDenied,
            "needsApproval",
        ),
        (
            Refusal::TooManyCalls,
            ErrorCode::LimitExceeded,
            "tooManyCalls",
        ),
        (
            Refusal::TooManyWaiting,
            ErrorCode::LimitExceeded,
            "tooManyWaiting",
        ),
    ] {
        assert_eq!(refusal.code(), code);
        assert_eq!(refusal.details()["reason"], reason);
    }
    assert_eq!(
        Refusal::TooManyCalls.to_string(),
        "an agent makes at most 60 calls a minute"
    );
}

proptest! {
    /// Whatever an agent asks for, it does only what reads, that its entry lists, and that the
    /// apps its user's roles give have.
    #[test]
    fn a_grant_never_exceeds_the_manifest_and_the_roles(
        mut reads in subsequence(READ.to_vec(), 0..=READ.len()),
        changes in subsequence(CHANGE.to_vec(), 0..=CHANGE.len()),
        trader: bool,
        command in prop::sample::select(Command::ALL),
        others: bool,
    ) {
        let listed = [reads.clone(), changes].concat();
        let roles = trader.then(|| "trader".to_owned()).into_iter().collect();
        let grant = grant_for(&desk(&listed), &roles);
        let theirs = |name: &str| trader || name != "risk__GetLimits";
        reads.retain(|name| theirs(name));
        prop_assert_eq!(usable(&grant), reads.clone());
        if let Asked::Tool(tool) = grant.command(command, others) {
            prop_assert_eq!(refusal(&grant, tool, 0).is_none(), reads.contains(&tool.name.as_str()));
        }
    }
}
