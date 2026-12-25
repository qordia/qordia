//! Reads what is posted to an MCP server. The server gets the same bytes and may read them with
//! another parser, so what two parsers could read differently is refused.

use std::collections::BTreeSet;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Map, Value};

use super::{Method, OutsideRequest};
use crate::refusal::Refusal;

/// The method that uses a tool.
const CALL: &str = "tools/call";

/// The others that go through: what a client needs to connect, to list the tools and to hear of
/// changes to them.
const PROTOCOL: [&str; 8] = [
    "initialize",
    "notifications/cancelled",
    "notifications/initialized",
    "notifications/progress",
    "ping",
    "server/discover",
    "subscriptions/listen",
    "tools/list",
];

/// The members of a JSON-RPC message that asks for something, and of one that answers.
const ASKS: [&str; 4] = ["id", "jsonrpc", "method", "params"];
const ANSWERS: [&str; 4] = ["error", "id", "jsonrpc", "result"];

/// A tool of an MCP server, by the server's name for it, and the arguments to use it with.
type Call = (String, Map<String, Value>);

/// The use of a tool that `request` asks an MCP server for, or `None` for what a client and a server do
/// to work together at all.
///
/// # Errors
///
/// A [`Refusal`] of a request that asks for more than that, or that the server could read as another
/// than the desk does.
pub(crate) fn read(request: &OutsideRequest) -> Result<Option<Call>, Refusal> {
    let OutsideRequest { headers, body, .. } = request;
    if request.method != Method::Post {
        // A 2025 server's stream of its own messages, and the end of a session.
        return body.is_empty().then_some(None).ok_or(Refusal::Unclear);
    }
    if !headers.get("content-type").is_none_or(|kind| is_json(kind)) {
        return Err(Refusal::Unclear);
    }
    let message = message(body).ok_or(Refusal::Unclear)?;
    let agrees = |name, value: Option<&str>| {
        let given = headers.get(name);
        given.is_none_or(|given| value == Some(given.as_str()))
    };
    let Some(method) = message.get("method") else {
        // The answer to a request of the server's own.
        let answers = message.keys().all(|key| ANSWERS.contains(&key.as_str()))
            && agrees("mcp-method", None)
            && agrees("mcp-name", None);
        return answers.then_some(None).ok_or(Refusal::Unclear);
    };
    let method = method.as_str().ok_or(Refusal::Unclear)?;
    if !message.keys().all(|key| ASKS.contains(&key.as_str())) {
        return Err(Refusal::Unclear);
    }
    if !agrees("mcp-method", Some(method)) {
        return Err(Refusal::HeaderDiffers);
    }
    if method != CALL {
        if !PROTOCOL.contains(&method) {
            return Err(Refusal::OnlyTools);
        }
        let unnamed = agrees("mcp-name", None);
        return unnamed.then_some(None).ok_or(Refusal::HeaderDiffers);
    }
    let (tool, arguments) = call(message)?;
    let repeated = headers
        .iter()
        .filter(|(name, _)| name.starts_with("mcp-param-"));
    let repeated = repeated.map(|(_, value)| decoded(value)).collect();
    let same = agrees("mcp-name", Some(&tool)) && has_all(&arguments, repeated);
    let call = same.then_some(Some((tool, arguments)));
    call.ok_or(Refusal::HeaderDiffers)
}

/// Whether `content_type` says JSON and no more. A server that heeds a `charset` would read the same
/// bytes as another text.
fn is_json(content_type: &str) -> bool {
    let plain = content_type.to_ascii_lowercase().replace(' ', "");
    ["application/json", "application/json;charset=utf-8"].contains(&plain.as_str())
}

/// The one JSON-RPC message in `body`, if every parser reads it the same.
fn message(body: &[u8]) -> Option<Map<String, Value>> {
    let text = core::str::from_utf8(body).ok()?;
    let message: Map<String, Value> = serde_json::from_str(text).ok()?;
    let version = message.get("jsonrpc").and_then(Value::as_str);
    (version == Some("2.0") && !repeats_a_key(text)).then_some(message)
}

/// The tool that the request `message` uses, and its arguments.
fn call(mut message: Map<String, Value>) -> Result<Call, Refusal> {
    let Some(Value::Object(mut params)) = message.remove("params") else {
        return Err(Refusal::Unclear);
    };
    let mistakable = |key: &String| {
        let known = ["arguments", "name", "task"].contains(&folded(key).as_str());
        known && *key != folded(key)
    };
    if params.keys().any(mistakable) {
        return Err(Refusal::Unclear);
    }
    if params.contains_key("task") {
        // The agent could neither read what comes of a task nor stop it.
        return Err(Refusal::OnlyTools);
    }
    match (params.remove("name"), params.remove("arguments")) {
        (Some(Value::String(tool)), Some(Value::Object(arguments))) => Ok((tool, arguments)),
        (Some(Value::String(tool)), None) => Ok((tool, Map::new())),
        _ => Err(Refusal::Unclear),
    }
}

/// `key` as a parser that takes keys in any case compares it: `ſ` is an `s` to some.
fn folded(key: &str) -> String {
    key.to_uppercase().to_lowercase()
}

/// Whether an object in `text`, which is JSON, has a key twice. Parsers differ on which one counts.
fn repeats_a_key(text: &str) -> bool {
    // The keys so far of each object that is open. An array has none.
    let mut open: Vec<BTreeSet<String>> = Vec::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once(['{', '[', '}', ']', '"']) {
        let mark = rest.as_bytes().get(before.len());
        rest = after;
        match mark {
            Some(b'{' | b'[') => open.push(BTreeSet::new()),
            Some(b'}' | b']') => drop(open.pop()),
            _ => {
                let (string, after) = after.split_at(string_end(after));
                rest = after.strip_prefix('"').unwrap_or(after);
                let is_key = rest.trim_start().starts_with(':');
                let mut again = || {
                    let keys = open.last_mut();
                    keys.is_none_or(|keys| !keys.insert(read_key(string)))
                };
                if is_key && again() {
                    return true;
                }
            }
        }
    }
    false
}

/// Where the string that `text` starts in ends.
fn string_end(text: &str) -> usize {
    let mut escaped = false;
    let end = text.bytes().position(|byte| {
        let ends = byte == b'"' && !escaped;
        escaped = byte == b'\\' && !escaped;
        ends
    });
    end.unwrap_or(text.len())
}

/// The key that `raw` stands for, without its escapes.
fn read_key(raw: &str) -> String {
    serde_json::from_str(&format!("\"{raw}\"")).unwrap_or_else(|_| raw.to_owned())
}

/// The value that an MCP client wrote into `header`.
fn decoded(header: &str) -> Vec<u8> {
    let encoded = header
        .strip_prefix("=?base64?")
        .and_then(|rest| rest.strip_suffix("?="));
    encoded.map_or_else(
        || header.into(),
        |encoded| STANDARD.decode(encoded).unwrap_or_default(),
    )
}

/// Whether `arguments` has each of the values `wanted`, at any depth of its objects. Only the server
/// knows which argument a header repeats.
fn has_all(arguments: &Map<String, Value>, mut wanted: BTreeSet<Vec<u8>>) -> bool {
    let mut rest: Vec<&Value> = arguments.values().collect();
    while !wanted.is_empty() {
        let Some(value) = rest.pop() else {
            return false;
        };
        match value {
            Value::Object(members) => rest.extend(members.values()),
            Value::String(text) => drop(wanted.remove(text.as_bytes())),
            Value::Bool(_) | Value::Number(_) => {
                wanted.remove(value.to_string().as_bytes());
            }
            Value::Null | Value::Array(_) => {}
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use serde_json::json;
    use url::Url;

    use super::*;

    fn request(method: Method, headers: &[(&str, &str)], body: &[u8]) -> OutsideRequest {
        let headers = headers.iter();
        let headers = headers.map(|(name, value)| ((*name).to_owned(), (*value).to_owned()));
        OutsideRequest {
            method,
            url: Url::parse("https://notes.acme.example/mcp").unwrap(),
            headers: headers.collect(),
            body: body.to_vec(),
        }
    }

    fn read_with(headers: &[(&str, &str)], body: &str) -> Result<Option<Call>, Refusal> {
        read(&request(Method::Post, headers, body.as_bytes()))
    }

    fn call_of(params: &Value) -> String {
        json!({ "jsonrpc": "2.0", "id": 1, "method": CALL, "params": params }).to_string()
    }

    #[test]
    fn a_use_of_a_tool_is_read_with_its_arguments() {
        let arguments = json!({ "query": "rates", "nested": [{ "query": 1 }] });
        let params = json!({ "name": "search", "arguments": arguments, "_meta": { "name": 1 } });
        let Value::Object(arguments) = arguments else {
            panic!("arguments are an object");
        };
        let search = Ok(Some(("search".to_owned(), arguments)));
        assert_eq!(read_with(&[], &call_of(&params)), search);
        let named = [("mcp-method", CALL), ("mcp-name", "search")];
        assert_eq!(read_with(&named, &call_of(&params)), search);
        let bare = read_with(&[], &call_of(&json!({ "name": "search" })));
        assert_eq!(bare, Ok(Some(("search".to_owned(), Map::new()))));
    }

    #[test]
    fn only_tools_and_what_they_need_go_through() {
        let ask =
            |method: &str| json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": {} });
        for method in PROTOCOL {
            assert_eq!(read_with(&[], &ask(method).to_string()), Ok(None));
        }
        for method in [
            "completion/complete",
            "logging/setLevel",
            "prompts/get",
            "resources/read",
            "tasks/get",
            "Tools/Call",
            "tools/call ",
        ] {
            let refused = read_with(&[], &ask(method).to_string());
            assert_eq!(refused, Err(Refusal::OnlyTools), "{method}");
        }
        let task = call_of(&json!({ "name": "export", "task": { "ttl": 60_000 } }));
        assert_eq!(read_with(&[], &task), Err(Refusal::OnlyTools));
        for answer in [
            json!({ "jsonrpc": "2.0", "id": 1, "result": { "action": "accept" } }),
            json!({ "jsonrpc": "2.0", "id": 1, "error": { "code": -1, "message": "no" } }),
        ] {
            assert_eq!(read_with(&[], &answer.to_string()), Ok(None));
        }
        for method in [Method::Get, Method::Delete] {
            assert_eq!(read(&request(method, &[], b"")), Ok(None));
            assert_eq!(read(&request(method, &[], b"{}")), Err(Refusal::Unclear));
        }
    }

    #[test]
    fn what_two_parsers_could_read_differently_is_refused() {
        let call = r#""jsonrpc":"2.0","id":1,"method":"tools/call""#;
        let with = |params: &str| format!(r#"{{{call},"params":{params}}}"#);
        let one = with(r#"{"name":"a"}"#);
        assert!(read_with(&[], &one).is_ok());
        let deep = format!("{}{}", "[".repeat(200), "]".repeat(200));
        for body in [
            String::new(),
            "tools/call".to_owned(),
            format!("[{one}]"),
            format!("\u{feff}{one}"),
            format!("{one}{{}}"),
            with(r#"{"name":"a","name":"b"}"#),
            with(r#"{"name":"a","n\u0061me":"b"}"#),
            with(r#"{"name":"a","arguments":{"x":[{"y":1,"y" :2}]}}"#),
            with(r#"{"name":"a","Name":"b"}"#),
            with("{\"name\":\"a\",\"argument\u{17f}\":{}}"),
            with(r#"{"name":"a","Task":{}}"#),
            with(r#"{"name":"a","arguments":[1]}"#),
            with(r#"{"name":["a"]}"#),
            with(r#"["a"]"#),
            with(&format!(r#"{{"name":"a","arguments":{{"x":{deep}}}}}"#)),
            format!(r#"{{{call},"method":"ping","params":{{"name":"a"}}}}"#),
            format!(r#"{{{call},"Method":"ping","params":{{"name":"a"}}}}"#),
            format!(r#"{{{call},"result":{{}},"params":{{"name":"a"}}}}"#),
            format!("{{{call}}}"),
            r#"{"id":1,"method":"tools/call","params":{"name":"a"}}"#.to_owned(),
            r#"{"jsonrpc":"2.0","method":7}"#.to_owned(),
            r#"{"jsonrpc":"2.0","id":1,"result":{},"Method":"tools/call"}"#.to_owned(),
        ] {
            assert_eq!(read_with(&[], &body), Err(Refusal::Unclear), "{body}");
        }
        for kind in ["application/json", "application/json; charset=UTF-8"] {
            assert!(read_with(&[("content-type", kind)], &one).is_ok(), "{kind}");
        }
        for kind in [
            "application/json; charset=utf-7",
            "application/json; charset=utf-8; charset=utf-7",
            "text/plain",
            "",
        ] {
            let refused = read_with(&[("content-type", kind)], &one);
            assert_eq!(refused, Err(Refusal::Unclear), "{kind}");
        }
        let latin = b"{\"jsonrpc\":\"2.0\",\"method\":\"ping\",\"id\":\"\xe9\"}";
        let latin = request(Method::Post, &[], latin);
        assert_eq!(read(&latin), Err(Refusal::Unclear));
    }

    #[test]
    fn a_header_that_disagrees_with_the_body_is_refused() {
        let arguments =
            json!({ "region": "eu", "deep": { "count": 3, "dry": true }, "city": "Zürich" });
        let call = call_of(&json!({ "name": "search", "arguments": arguments }));
        for (name, value) in [
            ("mcp-param-region", "eu"),
            ("mcp-param-region", "=?base64?ZXU=?="),
            ("mcp-param-count", "3"),
            ("mcp-param-dry", "true"),
            ("mcp-param-city", "=?base64?WsO8cmljaA==?="),
            ("mcp-protocol-version", "2026-07-28"),
        ] {
            assert!(
                read_with(&[(name, value)], &call).is_ok(),
                "{name}: {value}"
            );
        }
        let list = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
        for (body, name, value) in [
            (call.as_str(), "mcp-method", "tools/list"),
            (&call, "mcp-name", "delete"),
            // A listed tool's name never needs this form.
            (&call, "mcp-name", "=?base64?c2VhcmNo?="),
            (&call, "mcp-param-region", "us"),
            (&call, "mcp-param-city", "=?base64?!?="),
            (list, "mcp-method", "tools/call"),
            (list, "mcp-name", "search"),
        ] {
            let refused = read_with(&[(name, value)], body);
            assert_eq!(refused, Err(Refusal::HeaderDiffers), "{name}: {value}");
        }
    }

    /// A text with what JSON gives a meaning.
    const TEXT: &str = r#"[a-c"\\\{\}\[\]:, é]{0,4}"#;

    /// Objects in an array in an object, with keys and texts that look like JSON.
    fn any_json() -> impl Strategy<Value = Value> {
        let inner = proptest::collection::btree_map(TEXT, TEXT, 0..4);
        let list = proptest::collection::vec(inner, 0..4);
        proptest::collection::btree_map(TEXT, list, 0..4).prop_map(|value| json!(value))
    }

    proptest! {
        /// A message that a program wrote from a map has no key twice, whatever its texts hold.
        #[test]
        fn no_key_is_seen_twice_where_none_is(value in any_json()) {
            prop_assert!(!repeats_a_key(&value.to_string()));
            let pretty = serde_json::to_string_pretty(&value).unwrap();
            prop_assert!(!repeats_a_key(&pretty));
        }

        /// A key given again is seen wherever it stands.
        #[test]
        fn a_key_given_again_is_seen(value in any_json(), other in any_json(), key in TEXT) {
            let key = Value::from(key);
            let text = format!("[{other}, {{{key}: {value}, {key} : {other}}}]");
            prop_assert!(repeats_a_key(&text));
        }
    }
}
