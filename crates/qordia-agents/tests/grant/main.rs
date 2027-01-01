//! What agents may do, from whole manifests.
#![cfg(test)]

mod acts;
mod given;
mod native;
mod outside;
mod refusals;
mod requests;
mod support;

use std::collections::BTreeSet;
use std::sync::Arc;

use proptest::prelude::*;
use proptest::sample::subsequence;
use qordia_agents::{Approving, Asked, Catalogue, Grant, Permit, Refusal};
use qordia_core::{InstanceId, Limit};
use qordia_fdc3::Given;
use qordia_permissions::Command;
use qordia_types::fdc3_contexts;
use qordia_types::manifest_v1::ClipboardReach;
use serde_json::{Map, Value, json};
use support::{
    ASKS, CHANGE, READ, asks, desk, desk_where, grant, grant_for, grant_when, named, permit,
    permit_of, usable,
};

#[test]
fn an_app_without_an_agent_section_has_no_grant() {
    let desk = desk(&[]);
    let catalogue = Arc::new(Catalogue::new(desk.apps(), &[]));
    assert!(Grant::of(&desk.apps()[1], &catalogue, ASKS).is_none());
}

/// What a person must approve, and may allow until they sign out unless it cannot be undone.
fn assert_asks(grant: &Grant, name: &str) {
    let lasting = name != "orders__SendOrder";
    assert_eq!(
        permit_of(grant, name),
        Ok(Permit::Ask { lasting }),
        "{name}"
    );
}

#[test]
fn an_agent_uses_the_tools_it_lists_and_a_person_approves_those_that_change_something() {
    let all = [&READ[..], &CHANGE[..]].concat();
    let lists_all = grant(&all);
    assert_eq!(usable(&lists_all).len(), all.len());
    for name in READ {
        assert_eq!(permit_of(&lists_all, name), Ok(Permit::Go), "{name}");
    }
    for name in CHANGE {
        assert_asks(&lists_all, name);
    }
    assert_eq!(usable(&grant(&[])), [] as [&str; 0]);
    let finds = grant(&["find_apps"]);
    assert_eq!(permit_of(&finds, "find_apps"), Ok(Permit::Go));
    for name in ["get_context", "open_app"] {
        assert_eq!(permit_of(&finds, name), Err(Refusal::NotListed), "{name}");
    }
    let unknown = permit_of(&finds, "format_disk");
    assert_eq!(unknown, Err(Refusal::NotForAgents));
}

#[test]
fn a_stopped_agent_uses_no_tool_and_is_given_nothing() {
    let all = [&READ[..], &CHANGE[..]].concat();
    let stopped = grant(&all).stopped();
    assert_eq!(usable(&stopped), [] as [&str; 0]);
    for name in all {
        assert_eq!(permit_of(&stopped, name), Err(Refusal::Stopped), "{name}");
        assert!(stopped.usable(name).is_none(), "{name}");
    }
    let given = Given::Context {
        channel: "fdc3.channel.1",
        context_type: Some("fdc3.instrument"),
        source: "prices",
    };
    let allow = |_: &str| Some(ClipboardReach::Allow);
    assert!(grant(&[]).may_have(given, allow));
    assert!(!stopped.may_have(given, allow));
}

#[test]
fn policy_may_have_reads_ask_and_each_use_ask_anew() {
    let reads = Approving {
        reads: true,
        ..ASKS
    };
    let all = [&READ[..], &CHANGE[..]].concat();
    for name in &all {
        assert_asks(&grant_when(reads, &all), name);
    }
    let each = Approving {
        lasting: false,
        ..ASKS
    };
    let once = permit_of(&grant_when(each, &all), "open_app");
    assert_eq!(once, Ok(Permit::Ask { lasting: false }));
}

#[test]
fn a_desk_that_cannot_ask_refuses_what_needs_approval() {
    let nobody = Approving {
        person: false,
        ..ASKS
    };
    let all = [&READ[..], &CHANGE[..]].concat();
    let grant = grant_when(nobody, &all);
    assert_eq!(usable(&grant), READ);
    for name in CHANGE {
        assert_eq!(
            permit_of(&grant, name),
            Err(Refusal::NeedsApproval),
            "{name}"
        );
    }
}

#[test]
fn only_a_few_of_an_agents_intents_wait_for_a_result() {
    let grant = grant(&[&READ[..], &["raise_intent"]].concat());
    let most = Limit::AgentIntentsWaiting.max();
    let check = |name, waiting| match grant.call(name, &Map::new()) {
        Asked::Tool(tool) => permit(&grant, tool, waiting).err(),
        asked => panic!("{asked:?}"),
    };
    assert_eq!(check("raise_intent", most), Some(Refusal::TooManyWaiting));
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
    let grant = grant_for(&desk, &BTreeSet::new(), ASKS);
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
fn a_tool_says_which_channels_the_agent_may_read() {
    let channels = |tools: &Grant| {
        let tool = tools.tools().remove(0);
        let input = Value::Object(tool.input_schema);
        input["properties"]["channelId"]["enum"].clone()
    };
    let user: Vec<_> = (1..=8).map(|n| format!("fdc3.channel.{n}")).collect();
    let expected = [&["acme.orders".to_owned()], &user[..]].concat();
    assert_eq!(channels(&grant(&["get_context"])), json!(expected));

    let twice = json!({
        "userChannels": { "listensFor": ["fdc3.instrument"] },
        "appChannels": [{ "id": "fdc3.channel.1", "listensFor": ["fdc3.order"] }],
    });
    let desk = desk_where(&twice, &["get_context"]);
    let grant = grant_for(&desk, &BTreeSet::new(), ASKS);
    assert_eq!(channels(&grant), json!(user), "each once");
}

#[test]
fn an_agent_that_may_read_no_channel_has_no_tool_for_it() {
    let writes = json!({ "userChannels": { "broadcasts": ["fdc3.instrument"] } });
    let desk = desk_where(&writes, &["find_apps", "get_context"]);
    let grant = grant_for(&desk, &BTreeSet::new(), ASKS);
    assert_eq!(usable(&grant), ["find_apps"]);
}

/// MCP's revisions of 2025 take only an object as what a tool answers.
#[test]
fn a_tool_that_answers_says_with_what_and_refers_to_nothing_else() {
    let all = [&READ[..], &CHANGE[..]].concat();
    let silent = [
        "arrange_windows",
        "notify",
        "restore_workspace",
        "save_workspace",
        "share_context",
    ];
    for tool in grant(&all).tools() {
        let output = Value::Object(tool.output_schema);
        if silent.contains(&tool.name.as_str()) {
            assert_eq!(output, json!({}), "{}", tool.name);
            continue;
        }
        assert_eq!(output["type"], "object", "{}", tool.name);
        assert!(!output.to_string().contains("$ref"), "{}", tool.name);
    }
}

#[test]
fn each_command_is_the_agents_own_business_or_a_tool_or_refused() {
    let grant = grant(&[]);
    let asks = |command: Command, others| {
        let another = json!({ "instanceId": "other", "scope": "user" });
        let own = json!({ "instanceId": "me", "scope": "app" });
        asks(&grant, command, if others { &another } else { &own })
    };
    for (command, tool) in [
        (Command::ListApps, "find_apps"),
        (Command::ListWindows, "list_windows"),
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
        Command::ShowWindow,
        Command::MinimizeWindow,
        Command::MaximizeWindow,
        Command::RestoreWindow,
        Command::SnapWindow,
        Command::UnsnapWindow,
        Command::TabWindow,
        Command::UntabWindow,
        Command::ListWorkspaces,
        Command::DeleteWorkspace,
        Command::PublishWorkspace,
        Command::JoinChannel,
        Command::ListPrograms,
        Command::SignOut,
        Command::InspectDesk,
        Command::SetAnySetting,
    ] {
        assert_eq!(asks(command, false), "never");
    }
}

#[test]
fn what_has_rules_of_its_own_is_the_agents_own_business() {
    let grant = grant(&[]);
    for command in [
        Command::GetToken,
        Command::ListTools,
        Command::CallTool,
        Command::ListEndpoints,
        Command::GatewaySend,
        Command::SwitchTab,
    ] {
        assert_eq!(asks(&grant, command, &json!({})), "own");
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

#[test]
fn an_agent_opens_a_window_at_no_route_and_beside_no_other_and_moves_no_group() {
    let grant = grant(&[]);
    let beside = json!({ "snapTo": { "instanceId": "me", "side": "left" } });
    assert_eq!(asks(&grant, Command::LaunchApp, &beside), "never");
    let with = json!({ "tabWith": "me" });
    assert_eq!(asks(&grant, Command::LaunchApp, &with), "never");
    let at = json!({ "route": "/orders" });
    assert_eq!(asks(&grant, Command::LaunchApp, &at), "never");
    let plain = json!({ "appId": "chart", "size": { "width": 300, "height": 200 }, "route": null });
    assert_eq!(asks(&grant, Command::LaunchApp, &plain), "open_app");
    let along = |group: bool| json!({ "instanceId": "me", "group": group });
    assert_eq!(asks(&grant, Command::MoveWindow, &along(true)), "never");
    assert_eq!(asks(&grant, Command::MoveWindow, &along(false)), "own");
    let me = InstanceId::parse("me").unwrap();
    let as_tab = |command| named(grant.command(command, &json!({ "instanceId": "me" }), &me, true));
    assert_eq!(as_tab(Command::MoveWindow), "arrange_windows");
    assert_eq!(as_tab(Command::ResizeWindow), "arrange_windows");
    assert_eq!(as_tab(Command::CloseWindow), "own");
}

#[test]
fn an_agents_notification_has_no_buttons() {
    let grant = grant(&["notify"]);
    let notify = |notification: Value| {
        let args = json!({ "notification": notification });
        asks(&grant, Command::CreateNotification, &args)
    };
    assert_eq!(
        notify(json!({ "title": "Done", "body": "All of it" })),
        "notify"
    );
    let button = json!({ "title": "Go", "intent": "SendOrder" });
    let raises = json!({ "title": "Done", "actions": [button] });
    assert_eq!(notify(raises), "never");
    let about = json!({ "title": "Done", "context": { "type": "fdc3.order" } });
    assert_eq!(notify(about), "never", "modules give buttons for a context");
}

proptest! {
    /// Whatever an agent asks for, it does at once only what reads, that its entry lists, and that
    /// the apps its user's roles give have.
    #[test]
    fn a_grant_never_exceeds_the_manifest_and_the_roles(
        mut reads in subsequence(READ.to_vec(), 0..=READ.len()),
        changes in subsequence(CHANGE.to_vec(), 0..=CHANGE.len()),
        trader: bool,
        command in prop::sample::select(Command::ALL),
        others: bool,
        is_tab: bool,
    ) {
        let listed = [reads.clone(), changes].concat();
        let roles = trader.then(|| "trader".to_owned()).into_iter().collect();
        let grant = grant_for(&desk(&listed), &roles, ASKS);
        let theirs = |name: &str| trader || name != "risk__GetLimits";
        reads.retain(|name| theirs(name));
        let usable = usable(&grant);
        prop_assert!(usable.iter().all(|name| listed.contains(&name.as_str()) && theirs(name)));
        let me = InstanceId::parse("me").unwrap();
        let args = json!({ "instanceId": if others { "other" } else { "me" } });
        if let Asked::Tool(tool) = grant.command(command, &args, &me, is_tab) {
            let goes = permit(&grant, tool, 0) == Ok(Permit::Go);
            prop_assert_eq!(goes, reads.contains(&tool.name.as_str()));
        }
    }
}
