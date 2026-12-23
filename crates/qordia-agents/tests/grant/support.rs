//! A desk with an agent, and what its grant answers.

use std::collections::BTreeSet;
use std::sync::Arc;

use qordia_agents::{Asked, Calls, Catalogue, Grant, Refusal, Tool};
use qordia_core::{AppId, Timestamp};
use qordia_manifest::{Manifest, parse};
use qordia_permissions::Principal;
use qordia_types::fdc3::AppRequest;
use serde_json::{Value, json};
use url::Url;

pub(crate) const READ: [&str; 5] = [
    "find_apps",
    "get_context",
    "list_windows",
    "prices__GetPrice",
    "risk__GetLimits",
];

pub(crate) const CHANGE: [&str; 9] = [
    "arrange_windows",
    "notify",
    "open_app",
    "orders__SendOrder",
    "prices__SetAlert",
    "raise_intent",
    "restore_workspace",
    "save_workspace",
    "share_context",
];

/// A desk with an agent that lists `tools`, `prices` and `orders`, whose intents are tools, and
/// `risk`, which is for one role.
pub(crate) fn desk(tools: &[&str]) -> Manifest {
    let intents = |marked: Value| json!({ "intents": { "listensFor": marked } });
    let marked = |context: &str, risk: &str| json!({ "contexts": [context], "agent": { "description": "Does it.", "risk": risk } });
    let app = |id: &str, interop: Value| json!({ "appId": id, "title": id, "type": "other", "details": {}, "interop": interop });
    let mut prices = json!({
        "GetPrice": marked("fdc3.instrument", "read"),
        "SetAlert": marked("acme.alert", "change"),
        "ViewPrice": { "contexts": ["fdc3.instrument"] },
    });
    prices["GetPrice"]["contexts"] = json!(["fdc3.instrument", "acme.basket"]);
    let mut risk = app(
        "risk",
        intents(json!({ "GetLimits": marked("fdc3.instrument", "read") })),
    );
    risk["roles"] = json!(["trader"]);
    let orders = json!({ "SendOrder": marked("fdc3.order", "irreversible") });
    let manifest = json!({
        "platform": { "id": "acme", "name": "Acme" },
        "auth": {
            "issuer": "https://login.acme.example/",
            "clientId": "desk",
            "roles": { "grants": { "trader": ["traders"] } },
        },
        "apps": [
            {
                "appId": "assistant", "title": "Assistant", "type": "web",
                "details": { "url": "assistant/index.html" },
                "permissions": ["apps.launch", "windows.manage", "workspaces.manage"],
                "interop": {
                    "userChannels": { "listensFor": ["fdc3.instrument"] },
                    "appChannels": [
                        { "id": "acme.orders", "listensFor": ["fdc3.order"] },
                        { "id": "acme.alerts", "broadcasts": ["acme.alert"] },
                    ],
                },
                "agent": { "tools": tools },
            },
            app("prices", intents(prices)),
            app("orders", intents(orders)),
            risk,
        ],
    });
    let at = Url::parse("file:///desk/qordia.json").unwrap();
    parse(manifest.to_string().as_bytes(), &at).unwrap()
}

/// The grant of the agent of `desk`, for a user with `roles`.
pub(crate) fn grant_for(desk: &Manifest, roles: &BTreeSet<String>) -> Grant {
    let apps = desk.apps().iter();
    let theirs = apps.filter(|app| Principal::App(app).is_for(roles));
    let catalogue = Arc::new(Catalogue::new(theirs));
    Grant::of(&desk.apps()[0], &catalogue).unwrap()
}

pub(crate) fn grant(tools: &[&str]) -> Grant {
    grant_for(&desk(tools), &BTreeSet::from(["trader".to_owned()]))
}

pub(crate) fn usable(grant: &Grant) -> Vec<String> {
    grant.tools().into_iter().map(|tool| tool.name).collect()
}

/// Why an agent that has `grant`, and `waiting` intents that wait, may not make its first use of
/// `tool`.
pub(crate) fn refusal(grant: &Grant, tool: &Tool, waiting: usize) -> Option<Refusal> {
    let (agent, now) = (
        AppId::parse("assistant").unwrap(),
        Timestamp::from_millis(0),
    );
    let used = Calls::default().admit(&agent, grant, tool, waiting, now);
    used.err()
}

/// What `asked` comes to: the name of a tool, `own` or `never`.
pub(crate) fn named(asked: Asked<'_>) -> &str {
    match asked {
        Asked::Own => "own",
        Asked::Tool(tool) => &tool.name,
        Asked::Never => "never",
    }
}

pub(crate) fn request(kind: &str, payload: &Value) -> AppRequest {
    let meta = json!({ "requestUuid": "r1", "timestamp": "2026-12-02T11:30:00.000Z" });
    let request = json!({ "type": format!("{kind}Request"), "meta": meta, "payload": payload });
    serde_json::from_value(request).unwrap()
}
