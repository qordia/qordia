//! Which tool each FDC3 request of an agent is, if any.

use qordia_agents::Approving;
use qordia_core::AppId;
use qordia_permissions::Command;
use serde_json::{Map, Value, json};

use crate::support::{ASKS, asks, grant, grant_when, named, request, to};

/// Checks which tool each of `cases`, FDC3 requests and their payloads, is for an agent.
fn assert_requests(cases: impl IntoIterator<Item = (&'static str, Value, &'static str)>) {
    let grant = grant(&[]);
    for (kind, payload, expected) in cases {
        let request = request(kind, &payload);
        let asked = grant.request(&request, None);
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
        named(grant.request(&request, None)).to_owned()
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
    let raised = request(
        "raiseIntent",
        &json!({ "intent": "Any", "context": { "type": "t" } }),
    );
    let grant = grant(&[]);
    let raise = |app: &str, intent, runs| {
        let app = AppId::parse(app).unwrap();
        named(grant.request(&raised, Some(to(&app, intent, runs)))).to_owned()
    };
    assert_eq!(raise("prices", "GetPrice", true), "prices__GetPrice");
    assert_eq!(raise("prices", "SetAlert", true), "prices__SetAlert");
    assert_eq!(raise("prices", "SetAlert", false), "prices__SetAlert");
    let starts = raise("prices", "GetPrice", false);
    assert_eq!(starts, "raise_intent", "to start an app is no read");
    let unmarked = raise("prices", "ViewPrice", true);
    assert_eq!(unmarked, "raise_intent");
    // A module's id, which reads like the app's once in a tool's name.
    assert_eq!(raise("Prices", "GetPrice", true), "raise_intent");
}

#[test]
fn a_choice_of_apps_is_the_agents_own_business_where_it_may_raise_any_intent() {
    let raised = request(
        "raiseIntent",
        &json!({ "intent": "Any", "context": { "type": "t" } }),
    );
    let nobody = Approving {
        person: false,
        ..ASKS
    };
    let reads = Approving {
        reads: true,
        ..ASKS
    };
    let grant_that_asks = grant_when(reads, &["raise_intent"]);
    let looked_up = named(grant_that_asks.request(&raised, None));
    assert_eq!(looked_up, "raise_intent", "it says which apps there are");
    let choice = asks(&grant_that_asks, Command::Fdc3ChooseIntent, &json!({}));
    assert_eq!(choice, "own", "the user picks");
    for (grant, expected) in [
        (grant(&["raise_intent"]), "own"),
        (grant(&[]), "raise_intent"),
        (grant_when(nobody, &["raise_intent"]), "raise_intent"),
    ] {
        assert_eq!(named(grant.request(&raised, None)), expected);
        let choice = asks(&grant, Command::Fdc3ChooseIntent, &json!({}));
        assert_eq!(choice, expected);
    }
}

#[test]
fn an_agent_that_shares_may_get_the_channel_it_declares() {
    let grant = grant(&["share_context"]);
    let gets = |channel| {
        let request = request("getOrCreateChannel", &json!({ "channelId": channel }));
        named(grant.request(&request, None)).to_owned()
    };
    assert_eq!(gets("acme.alerts"), "own");
    assert_eq!(gets("acme.other"), "never");
}

#[test]
fn no_agent_opens_a_native_app_whichever_way_it_asks() {
    let grant = grant(&["open_app"]);
    let ways = |id: &str| {
        let open = request("open", &json!({ "app": { "appId": id } }));
        let input = Map::from_iter([("appId".to_owned(), id.into())]);
        [
            asks(&grant, Command::LaunchApp, &json!({ "appId": id })),
            named(grant.request(&open, None)).to_owned(),
            named(grant.call("open_app", &input)).to_owned(),
        ]
    };
    for id in ["excel", "excel@acme.example"] {
        assert_eq!(ways(id), ["never"; 3], "{id}");
    }
    assert_eq!(ways("prices"), ["open_app"; 3]);
    assert_eq!(ways("sheet"), ["open_app"; 3], "it is not the native one");
}
