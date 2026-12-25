//! What an agent may ask of models and MCP servers.

use qordia_agents::{Grant, Method, Outside, OutsideRequest, Permit, Refusal};
use qordia_core::Limit;
use serde_json::{Map, json};
use url::Url;

use crate::support::{grant, named, permit, usable};

const NOTES: &str = "https://notes.acme.example/mcp";
const CLAUDE: &str = "https://api.anthropic.com/v1/messages";

fn post(url: &str, body: String) -> OutsideRequest {
    let headers = [
        ("content-type", "application/json"),
        ("authorization", "Bearer placeholder"),
        ("x-forwarded-for", "10.0.0.1"),
    ];
    OutsideRequest {
        method: Method::Post,
        url: Url::parse(url).unwrap(),
        headers: headers
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .into(),
        body: body.into_bytes(),
    }
}

/// The id of the endpoint that a request to `url` is for.
fn endpoint(grant: &Grant, url: &str) -> Result<String, Refusal> {
    let mut request = post(url, String::new());
    request.method = Method::Get;
    let (endpoint, _) = grant.outside(&mut request)?;
    Ok(endpoint.id.clone())
}

#[test]
fn an_agent_reaches_the_endpoints_that_it_lists() {
    let grant = grant(&[]);
    let reaches = |url| endpoint(&grant, url);
    assert_eq!(
        reaches("https://api.anthropic.com/v1/messages?beta=true"),
        Ok("claude".to_owned())
    );
    assert_eq!(reaches(NOTES), Ok("notes".to_owned()));
    for elsewhere in [
        "https://api.anthropic.com/",
        "https://api.anthropic.com.evil.example/v1/messages",
        "http://api.anthropic.com/v1/messages",
        "https://notes.acme.example/mcp/admin",
        "https://notes.acme.example/mcp?as=admin",
        "https://generativelanguage.googleapis.com/v1beta/models",
    ] {
        assert_eq!(reaches(elsewhere), Err(Refusal::NoEndpoint), "{elsewhere}");
    }
    let stopped = grant.clone().stopped();
    assert_eq!(endpoint(&stopped, CLAUDE), Err(Refusal::Stopped));
}

#[test]
fn a_request_goes_on_with_what_it_may_have() {
    let grant = grant(&[]);
    let body = json!({ "model": "claude-opus-5-6" }).to_string();
    let mut request = post(&format!("{CLAUDE}?key=mine"), body);
    let (_, asks) = grant.outside(&mut request).unwrap();
    let Outside::Model(Some(model)) = asks else {
        panic!("{asks:?} names no model");
    };
    assert_eq!(model, "claude-opus-5-6");
    assert_eq!(request.headers.keys().collect::<Vec<_>>(), ["content-type"]);
    assert_eq!(request.url.as_str(), CLAUDE);
}

#[test]
#[cfg_attr(miri, ignore = "32 MiB, slow under Miri; the test step runs it")]
fn a_request_has_a_size_that_goes_by_its_endpoint() {
    let grant = grant(&[]);
    for (url, limit) in [
        (CLAUDE, Limit::ModelRequestBytes),
        (NOTES, Limit::McpRequestBytes),
    ] {
        let ping = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
        let asks = |size: usize| {
            let padding = " ".repeat(size - ping.len());
            let mut request = post(url, format!("{ping}{padding}"));
            grant.outside(&mut request).map(|(it, _)| it.id.clone())
        };
        assert!(asks(limit.max()).is_ok(), "{url}");
        assert_eq!(asks(limit.max() + 1), Err(Refusal::TooLarge(limit)));
    }
}

#[test]
fn a_servers_tool_is_used_as_its_risk_says_and_through_the_gateway_alone() {
    let grant = grant(&["notes__search", "notes__delete"]);
    let uses = |name: &str| {
        let params = json!({ "name": name, "arguments": { "id": 7 } });
        let call = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params });
        let mut request = post(NOTES, call.to_string());
        match grant.outside(&mut request)?.1 {
            Outside::Tool(tool, theirs, arguments) => {
                assert_eq!((theirs.as_str(), &arguments["id"]), (name, &json!(7)));
                permit(&grant, tool, 0)
            }
            other => panic!("{other:?} is no use of a tool"),
        }
    };
    assert_eq!(uses("search"), Ok(Permit::Go));
    assert_eq!(uses("delete"), Ok(Permit::Ask { lasting: false }));
    assert_eq!(uses("post"), Err(Refusal::NotListed));
    assert_eq!(uses("format_disk"), Err(Refusal::NotForAgents));

    assert_eq!(named(grant.call("notes__search", &Map::new())), "never");
    assert_eq!(
        usable(&grant),
        [] as [&str; 0],
        "only the server describes them"
    );
}
