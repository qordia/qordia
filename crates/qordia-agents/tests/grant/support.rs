//! A desk with an agent, and what its grant answers.

use std::collections::BTreeSet;
use std::sync::Arc;

use qordia_agents::{Approving, Asked, Calls, Catalogue, Grant, Permit, Refusal, Tool};
use qordia_core::{AppId, InstanceId, Timestamp};
use qordia_fdc3::Handler;
use qordia_manifest::{Manifest, parse};
use qordia_permissions::{Command, Principal};
use qordia_types::fdc3::AppRequest;
use serde_json::{Map, Value, json};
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
    let interop = json!({
        "userChannels": { "listensFor": ["fdc3.instrument"] },
        "appChannels": [
            { "id": "acme.orders", "listensFor": ["fdc3.order"] },
            { "id": "acme.alerts", "broadcasts": ["acme.alert"] },
        ],
    });
    desk_where(&interop, tools)
}

/// [`desk`], where the agent has `interop`.
pub(crate) fn desk_where(interop: &Value, tools: &[&str]) -> Manifest {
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
    let excel = json!({
        "appId": "excel@acme.example", "title": "Excel", "type": "native",
        "details": { "path": "excel.exe" },
        "native": { "contexts": {
            "fdc3.instrument": ["/new", "/symbol:{id.ticker}"],
            "acme.six": ["{a}", "{b}", "{c}", "{d}", "{e}", "{f}"],
            "acme.seven": ["{a}", "{b}", "{c}", "{d}", "{e}", "{f}", "{g}"],
        } },
        "interop": intents(json!({ "ViewSheet": { "contexts": ["fdc3.instrument"] } })),
    });
    let orders = json!({ "SendOrder": marked("fdc3.order", "irreversible") });
    let manifest = json!({
        "platform": { "id": "acme", "name": "Acme" },
        "auth": {
            "issuer": "https://login.acme.example/",
            "clientId": "desk",
            "roles": { "grants": { "trader": ["traders"] } },
        },
        "agents": { "endpoints": [
            { "id": "claude", "kind": "model", "url": "https://api.anthropic.com/v1/", "auth": { "type": "key" },
              "model": { "name": "claude-opus-5-6", "api": "anthropic-messages" } },
            { "id": "gemini", "kind": "model", "url": "https://generativelanguage.googleapis.com/", "auth": { "type": "key" } },
            { "id": "notes", "kind": "mcp", "url": "https://notes.acme.example/mcp", "auth": { "type": "none" },
              "tools": { "search": { "risk": "read" }, "delete": { "risk": "irreversible" }, "post": { "risk": "change" } } },
        ] },
        "apps": [
            {
                "appId": "assistant", "title": "Assistant", "type": "web",
                "details": { "url": "assistant/index.html" },
                "permissions": ["apps.launch", "windows.manage", "workspaces.manage"],
                "interop": interop,
                "agent": { "endpoints": ["claude", "notes"], "tools": tools },
            },
            app("prices", intents(prices)),
            app("orders", intents(orders)),
            risk,
            app("sheet", json!({})),
            { "appId": "sheet@acme.example", "title": "Sheet", "type": "native", "details": { "path": "sheet.exe" } },
            excel,
        ],
    });
    let at = Url::parse("file:///desk/qordia.json").unwrap();
    parse(manifest.to_string().as_bytes(), &at).unwrap()
}

/// The rules of a desk that no policy narrows.
pub(crate) const ASKS: Approving = Approving::by(true);

/// The grant of the agent of `desk`, for a user with `roles` who approves as `approving` says.
pub(crate) fn grant_for(desk: &Manifest, roles: &BTreeSet<String>, approving: Approving) -> Grant {
    let apps = desk.apps().iter();
    let theirs = apps.filter(|app| Principal::App(app).is_for(roles));
    let catalogue = Arc::new(Catalogue::new(theirs, desk.endpoints()));
    Grant::of(&desk.apps()[0], &catalogue, approving).unwrap()
}

pub(crate) fn grant_when(approving: Approving, tools: &[&str]) -> Grant {
    let trader = BTreeSet::from(["trader".to_owned()]);
    grant_for(&desk(tools), &trader, approving)
}

pub(crate) fn grant(tools: &[&str]) -> Grant {
    grant_when(ASKS, tools)
}

pub(crate) fn usable(grant: &Grant) -> Vec<String> {
    grant.tools().into_iter().map(|tool| tool.name).collect()
}

/// How an agent that has `grant`, and `waiting` intents that wait, may make its first use of `tool`.
pub(crate) fn permit(grant: &Grant, tool: &Tool, waiting: usize) -> Result<Permit, Refusal> {
    let (agent, now) = (
        AppId::parse("assistant").unwrap(),
        Timestamp::from_millis(0),
    );
    Calls::default().admit(&agent, grant, tool, waiting, now)
}

/// The same for the tool `name`.
pub(crate) fn permit_of(grant: &Grant, name: &str) -> Result<Permit, Refusal> {
    match grant.call(name, &Map::new()) {
        Asked::Tool(tool) => permit(grant, tool, 0),
        _ => Err(Refusal::NotForAgents),
    }
}

/// What the agent's instance `me`, in a frame of its own, asks for with `command` and `args`.
pub(crate) fn asks(grant: &Grant, command: Command, args: &Value) -> String {
    let me = InstanceId::parse("me").unwrap();
    named(grant.command(command, args, &me, false)).to_owned()
}

/// Where a raise of `intent` goes, if `app` takes it, which `runs`.
pub(crate) const fn to<'a>(app: &'a AppId, intent: &'a str, runs: bool) -> Handler<'a> {
    Handler { app, intent, runs }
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
