//! The models and MCP servers that agents call through the desk.

use std::collections::BTreeSet;

use qordia_core::{Limit, Scope};
use qordia_manifest::{Endpoint, EndpointAuth, EndpointKind, KeyHeader, Manifest, parse};
use qordia_types::manifest_v1::ToolRisk;
use serde_json::{Value, json};
use url::Url;

use crate::support::{issues, local, problems};

/// A desk that signs in, whose agent, `assistant`, calls a model and an MCP server.
fn desk() -> Value {
    json!({
        "platform": { "id": "acme", "name": "Acme" },
        "auth": {
            "issuer": "https://login.acme.example", "clientId": "desk",
            "scopes": ["api://research/use", "api://research/read", "api://research/notes/read",
                       "api://state/use", "trades"],
        },
        "agents": { "endpoints": [
            { "id": "claude", "kind": "model", "url": "https://api.anthropic.com/v1/messages",
              "auth": { "type": "key" } },
            { "id": "local", "kind": "model", "url": "http://localhost:11434/v1/",
              "auth": { "type": "none" } },
            { "id": "research", "kind": "mcp", "url": "https://mcp.acme.example/mcp",
              "auth": { "type": "broker", "scopes": ["api://research/use"] },
              "tools": { "search_notes": { "risk": "read" }, "notes.post": { "risk": "change" } } },
        ] },
        "apps": [
            { "appId": "assistant", "title": "Assistant", "type": "web",
              "details": { "url": "assistant/index.html" }, "auth": { "scopes": ["trades"] },
              "agent": { "tools": ["find_apps", "research__search_notes"],
                         "endpoints": ["claude", "research"] } },
            { "appId": "notes", "title": "Notes", "type": "web",
              "details": { "url": "notes/index.html" },
              "auth": { "scopes": ["api://research/read"] } },
        ],
    })
}

/// What [`problems`] finds in the desk once `change` has changed it.
fn found(change: impl FnOnce(&mut Value)) -> Vec<(String, String)> {
    problems(desk(), change)
}

/// The problem of the one issue there is, at `path`, once the endpoint `index` has the `fields`.
fn problem(index: usize, fields: Value, path: &str) -> String {
    let found = found(|desk| {
        desk["apps"][0]["agent"] = json!({ "tools": [] });
        let endpoint = desk["agents"]["endpoints"][index].as_object_mut().unwrap();
        let Value::Object(fields) = fields else {
            panic!("fields are an object");
        };
        endpoint.extend(fields);
    });
    let [(at, problem)] = <[_; 1]>::try_from(found).unwrap();
    assert_eq!(at, format!("agents.endpoints[{index}].{path}"));
    problem
}

fn parsed(desk: &Value, location: &Url) -> Manifest {
    parse(desk.to_string().as_bytes(), location).unwrap()
}

fn url(raw: &str) -> Url {
    Url::parse(raw).unwrap()
}

#[test]
fn a_desk_lists_what_its_agents_call_and_how_it_signs_in_there() {
    let mut desk = desk();
    desk["agents"]["endpoints"][0]["auth"]["header"] = json!("x-api-key");
    let desk = parsed(&desk, &local());
    let [claude, local, research] = desk.endpoints() else {
        panic!("it has three endpoints");
    };
    assert_eq!(claude.auth, EndpointAuth::Key(Some(KeyHeader::XApiKey)));
    assert_eq!(
        (local.id.as_str(), &local.auth),
        ("local", &EndpointAuth::None)
    );
    assert_eq!(research.kind, EndpointKind::Mcp);
    let scopes = BTreeSet::from([Scope::parse("api://research/use").unwrap()]);
    assert_eq!(research.auth, EndpointAuth::Broker(scopes));
    assert_eq!(research.tools["search_notes"], ToolRisk::Read);
    assert_eq!(research.tools["notes.post"], ToolRisk::Change);
}

#[test]
fn a_model_endpoint_can_say_what_to_ask_for() {
    let max = Limit::ModelNameLength.max();
    let model = |name: &str| json!({ "name": name, "api": "openai-chat-completions" });
    for name in ["qwen3:8b", "meta/llama-4@latest", &"m".repeat(max)] {
        let mut desk = desk();
        desk["agents"]["endpoints"][1]["model"] = model(name);
        let desk = parsed(&desk, &local());
        let named = desk.endpoints().iter().map(|it| json!(it.model));
        assert_eq!(
            named.collect::<Vec<_>>(),
            [Value::Null, model(name), Value::Null]
        );
    }

    for name in ["", "sell all of it", &"m".repeat(max + 1)] {
        let problem = problem(0, json!({ "model": model(name) }), "model.name");
        assert_eq!(problem, format!("`{name}` is not the name of a model"));
    }
    let problem = problem(2, json!({ "model": model("qwen3:8b") }), "model");
    assert_eq!(problem, "an MCP server has no model");
}

#[test]
fn an_endpoint_covers_what_its_url_says() {
    let desk = parsed(&desk(), &local());
    let covers = |endpoint: &Endpoint, raw: &str| endpoint.covers(&url(raw));
    let [claude, local, research] = desk.endpoints() else {
        panic!("it has three endpoints");
    };
    assert!(covers(claude, "https://api.anthropic.com/v1/messages"));
    assert!(covers(
        claude,
        "https://API.anthropic.com:443/v1/messages?beta=true"
    ));
    for other in [
        "https://api.anthropic.com/v1/messages/count_tokens",
        "https://api.anthropic.com/v1/messagesX",
        "https://api.anthropic.com/v1/files",
        "https://api.anthropic.com./v1/messages",
        "https://user@api.anthropic.com/v1/messages",
        "https://api.anthropic.com:8443/v1/messages",
        "http://api.anthropic.com/v1/messages",
    ] {
        assert!(!covers(claude, other), "{other}");
    }
    assert!(covers(local, "http://localhost:11434/v1/chat/completions"));
    for other in [
        "http://localhost:11434/v1",
        "http://localhost:11434/v1/../api/delete",
        "http://localhost:11434/v1/%2e%2e/api/delete",
        "http://localhost:11434/v1/..%2fapi/delete",
        r"http://localhost:11434/v1/..\api\delete",
        "http://127.0.0.1:11434/v1/models",
    ] {
        assert!(!covers(local, other), "{other}");
    }
    assert!(covers(research, "https://mcp.acme.example/mcp"));
    for other in [
        "https://mcp.acme.example/mcp/",
        "https://mcp.acme.example/mcp?as=admin",
    ] {
        assert!(!covers(research, other), "{other}");
    }
}

#[test]
fn a_desk_from_the_network_is_kept_from_this_computer() {
    let kept = |location: &str| {
        let desk = parsed(&desk(), &url(location));
        let endpoints = desk.endpoints().iter();
        let kept = endpoints.filter(|endpoint| desk.is_kept_from(endpoint));
        kept.map(|endpoint| endpoint.id.as_str())
            .collect::<String>()
    };
    assert_eq!(kept("https://desks.acme.example/qordia.json"), "local");
    assert_eq!(kept("http://localhost:8080/qordia.json"), "");
    assert_eq!(kept("file:///C:/desk/qordia.json"), "");
}

#[test]
fn an_endpoint_has_an_id_and_a_url_of_its_own() {
    assert_eq!(
        problem(0, json!({ "id": "Claude" }), "id"),
        "`Claude` is not an endpoint's name"
    );
    // An agent has no tools of its own to mix up with an endpoint's.
    let mut named = desk();
    named["apps"][0]["appId"] = json!("claude");
    parsed(&named, &local());
    for taken in ["claude", "notes"] {
        let expected = format!("`{taken}` is an app's or another endpoint's name");
        assert_eq!(problem(1, json!({ "id": taken }), "id"), expected);
    }
    for (raw, expected) in [
        (
            "v1/messages",
            "`v1/messages` is not a valid URL: relative URL without a base",
        ),
        (
            "http://models.acme.example/",
            "`http://models.acme.example/` is not https or http on localhost",
        ),
        (
            "https://acme.example/v1?a=b",
            "`https://acme.example/v1?a=b` has a query or a fragment",
        ),
        ("https://key@acme.example/v1", "it has a user or a password"),
        (
            "https://:key@acme.example/v1",
            "it has a user or a password",
        ),
    ] {
        assert_eq!(problem(0, json!({ "url": raw }), "url"), expected);
    }
    for (index, raw, other) in [
        (1, "https://api.anthropic.com/v1/", "claude"),
        (1, "https://api.anthropic.com/v1/messages", "claude"),
        (2, "http://localhost:11434/v1/mcp", "local"),
    ] {
        let expected = format!("`{other}` covers the same URL");
        assert_eq!(problem(index, json!({ "url": raw }), "url"), expected);
    }
}

#[test]
fn how_an_endpoint_signs_in_has_only_what_it_needs() {
    for (auth, path, expected) in [
        (
            json!({ "type": "none", "header": "api-key" }),
            "auth.header",
            "only `key` has a header of its own",
        ),
        (
            json!({ "type": "key", "scopes": ["trades"] }),
            "auth.scopes",
            "only `broker` has scopes",
        ),
        (json!({ "type": "broker" }), "auth.scopes", "it is empty"),
        (
            json!({ "type": "broker", "scopes": ["other"] }),
            "auth.scopes",
            "`other` is not one of the desk's scopes",
        ),
    ] {
        assert_eq!(problem(0, json!({ "auth": auth }), path), expected);
    }
}

#[test]
fn no_agent_has_a_token_that_an_endpoint_takes() {
    let given = |scope: &str| found(|desk| desk["apps"][0]["auth"]["scopes"] = json!([scope]));
    // The app `notes` has one too, and is no agent.
    for scope in [
        "api://research/use",
        "api://research/read",
        "api://research/notes/read",
    ] {
        let expected = format!("`{scope}` is for the endpoint `research`");
        assert_eq!(given(scope), [("apps[0].auth.scopes".to_owned(), expected)]);
    }
    let shared = found(|desk| {
        desk["state"] = json!({ "remote": {
            "url": "https://state.acme.example", "scopes": ["api://state/use"],
        } });
        desk["agents"]["endpoints"][0]["auth"] =
            json!({ "type": "broker", "scopes": ["api://state/use"] });
    });
    let expected = "`api://state/use` is for the state service".to_owned();
    assert_eq!(
        shared,
        [("agents.endpoints[0].auth.scopes".to_owned(), expected)]
    );
}

#[test]
fn an_mcp_server_has_tools_by_the_names_mcp_allows() {
    let tool = |name: &str| json!({ "tools": { name: { "risk": "read" } } });
    assert_eq!(
        problem(1, tool("a"), "tools"),
        "only an MCP server has tools"
    );
    let max = Limit::EndpointToolNameLength.max();
    let named = |name: &str| {
        found(|desk| {
            desk["agents"]["endpoints"][2]["tools"] = tool(name)["tools"].clone();
            desk["apps"][0]["agent"]["tools"] = json!([format!("research__{name}")]);
        })
    };
    for name in ["", "a b", "a/b", "caf\u{e9}", &"n".repeat(max + 1)] {
        let expected = format!("`{name}` is not the name of an MCP tool");
        let path = format!("agents.endpoints[2].tools[{}]", json!(name));
        assert_eq!(named(name), [(path, expected)]);
    }
    let mut desk = desk();
    desk["agents"]["endpoints"][2]["tools"][&"n".repeat(max)] = json!({ "risk": "read" });
    parsed(&desk, &local());
}

#[test]
fn an_agent_lists_endpoints_the_desk_has_and_tools_of_those() {
    let found = found(|desk| {
        desk["apps"][0]["agent"] = json!({
            "endpoints": ["claude", "gpt", "claude"],
            "tools": ["research__search_notes", "research__other"],
        });
    });
    let expected = [
        (
            "tools[0]",
            "`research__search_notes` is a tool of `research`, which the agent may not call",
        ),
        ("tools[1]", "the desk has no tool `research__other`"),
        ("endpoints[1]", "the desk has no endpoint `gpt`"),
        ("endpoints[2]", "`claude` is already in this list"),
    ];
    let expected =
        expected.map(|(at, problem)| (format!("apps[0].agent.{at}"), problem.to_owned()));
    assert_eq!(found, expected);
}

#[test]
fn endpoints_and_their_tools_are_capped_at_the_boundary() {
    let endpoints = |count: usize| {
        let mut desk = desk();
        let each = (0..count).map(|n| {
            json!({ "id": format!("e{n}"), "kind": "model", "auth": { "type": "none" },
                    "url": format!("https://e{n}.acme.example/") })
        });
        desk["agents"]["endpoints"] = each.collect();
        desk["apps"][0]["agent"] = json!({ "tools": [] });
        desk
    };
    let max = Limit::AgentEndpoints.max();
    assert_eq!(parsed(&endpoints(max), &local()).endpoints().len(), max);
    assert_eq!(
        issues(&endpoints(max + 1).to_string())[0].path,
        "agents.endpoints"
    );

    let tools = |count: usize| {
        let mut desk = desk();
        let each = (0..count).map(|n| (format!("t{n}"), json!({ "risk": "read" })));
        desk["agents"]["endpoints"][2]["tools"] = Value::Object(each.collect());
        desk["apps"][0]["agent"]["tools"] = json!([]);
        desk
    };
    let max = Limit::EndpointTools.max();
    assert_eq!(
        parsed(&tools(max), &local()).endpoints()[2].tools.len(),
        max
    );
    let over = issues(&tools(max + 1).to_string());
    assert_eq!(over[0].path, "agents.endpoints[2].tools");
}
