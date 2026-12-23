//! Agents, and the intents that apps mark as tools for them.

use qordia_core::Limit;
use qordia_manifest::parse;
use serde_json::{Value, json};

use crate::support::{issues, local};

/// The desk of an agent, `assistant`, and of `prices`, whose intent `GetPrice` is a tool.
fn desk() -> Value {
    json!({
        "platform": { "id": "acme", "name": "Acme" },
        "apps": [
            { "appId": "assistant", "title": "Assistant", "type": "web",
              "details": { "url": "assistant/index.html" },
              "permissions": ["windows.manage"],
              "agent": { "tools": ["find_apps", "list_windows", "acme-prices__GetPrice"] } },
            { "appId": "Acme.Prices", "title": "Prices", "type": "other", "details": {},
              "interop": { "intents": { "listensFor": { "GetPrice": {
                  "contexts": ["fdc3.instrument"],
                  "agent": { "description": "Gives the price of an instrument.", "risk": "read" }
              } } } } },
        ],
    })
}

/// The path and the problem of each issue of the desk once `change` has changed it.
fn found(change: impl FnOnce(&mut Value)) -> Vec<(String, String)> {
    let mut desk = desk();
    change(&mut desk);
    let found = issues(&desk.to_string()).into_iter();
    found.map(|issue| (issue.path, issue.problem)).collect()
}

/// The one issue of the desk whose `GetPrice` has the description `text`.
fn described(text: &str) -> (String, String) {
    let found = found(|desk| {
        let intent = &mut desk["apps"][1]["interop"]["intents"]["listensFor"]["GetPrice"];
        intent["agent"]["description"] = json!(text);
    });
    let [issue] = <[_; 1]>::try_from(found).unwrap();
    issue
}

#[test]
fn an_agent_lists_the_desks_tools_and_the_intents_apps_mark() {
    let desk = parse(desk().to_string().as_bytes(), &local()).unwrap();
    let agent = desk.apps()[0].record.agent.as_ref().unwrap();
    assert_eq!(agent.tools.len(), 3);
    assert!(desk.apps()[1].intents["GetPrice"].agent.is_some());
}

#[test]
fn an_agent_lists_only_tools_that_exist_with_the_permission_they_need() {
    let found = found(|desk| {
        desk["apps"][0]["permissions"] = json!([]);
        desk["apps"][0]["agent"]["tools"] = json!([
            "get_context",
            "list_windows",
            "open_app",
            "restore_workspace",
            "acme-prices__GetNews",
            "Acme.Prices__GetPrice",
            "get_context",
        ]);
    });
    let expected = [
        (1, "`list_windows` needs the `windows.manage` permission"),
        (2, "`open_app` needs the `apps.launch` permission"),
        (
            3,
            "`restore_workspace` needs the `workspaces.manage` permission",
        ),
        (4, "the desk has no tool `acme-prices__GetNews`"),
        (5, "the desk has no tool `Acme.Prices__GetPrice`"),
        (6, "`get_context` is already in this list"),
    ];
    let expected =
        expected.map(|(j, problem)| (format!("apps[0].agent.tools[{j}]"), problem.to_owned()));
    assert_eq!(found, expected);
}

#[test]
fn an_agent_has_no_session_no_intents_and_no_permission_beyond_its_tools() {
    let forbidden = [
        "state.shared",
        "workspaces.publish",
        "auth.signOut",
        "channels.manage",
        "settings.manage",
    ];
    let found = found(|desk| {
        let agent = &mut desk["apps"][0];
        agent["permissions"] = json!(["windows.manage"]);
        let permissions = agent["permissions"].as_array_mut().unwrap();
        permissions.extend(forbidden.map(Value::from));
        agent["session"] = json!("acme");
        agent["interop"] = json!({ "intents": { "listensFor": { "Ask": { "contexts": [] } } } });
    });
    let mut paths: Vec<_> = (1..=forbidden.len())
        .map(|j| format!("apps[0].permissions[{j}]"))
        .collect();
    paths.push("apps[0].session".to_owned());
    paths.push("apps[0].interop.intents.listensFor".to_owned());
    let found: Vec<_> = found.into_iter().map(|(path, _)| path).collect();
    assert_eq!(found, paths);
}

#[test]
fn an_agent_of_type_other_with_a_session_has_one_problem() {
    let found = found(|desk| {
        desk["apps"][1] = json!({ "appId": "prices", "title": "P", "type": "other", "details": {},
            "session": "acme", "agent": { "tools": [] } });
        desk["apps"][0]["agent"]["tools"] = json!([]);
    });
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "apps[1].session");
}

#[test]
fn an_intents_description_is_text_that_people_can_see() {
    let at = r#"apps[1].interop.intents.listensFor["GetPrice"].agent.description"#;
    let hidden = "Gives a price.\u{e0049}\u{e0047}";
    for (text, problem) in [
        (" ", "it is empty"),
        (
            "One line.\nTwo.",
            "it holds U+000A, which people do not see",
        ),
        (
            "Gives\u{200b} a price.",
            "it holds U+200B, which people do not see",
        ),
        (
            "Gives \u{202e}a price.",
            "it holds U+202E, which people do not see",
        ),
        (hidden, "it holds U+E0049, which people do not see"),
    ] {
        assert_eq!(described(text), (at.to_owned(), problem.to_owned()));
    }
}

#[test]
fn an_intent_that_takes_no_context_is_no_tool() {
    let found = found(|desk| {
        let handled = &mut desk["apps"][1]["interop"]["intents"]["listensFor"];
        handled["GetPrice"]["contexts"] = json!([]);
    });
    let at = r#"apps[1].interop.intents.listensFor["GetPrice"].contexts"#;
    let problem = "it takes no context, so no agent could use it";
    assert_eq!(found, [(at.to_owned(), problem.to_owned())]);
}

#[test]
fn an_intents_description_is_capped_in_characters() {
    let max = Limit::ToolDescriptionChars.max();
    let mut desk = desk();
    let handled = &mut desk["apps"][1]["interop"]["intents"]["listensFor"];
    handled["GetPrice"]["agent"]["description"] = json!("é".repeat(max));
    assert!(parse(desk.to_string().as_bytes(), &local()).is_ok());
    let (_, problem) = described(&"é".repeat(max + 1));
    assert!(
        problem.contains("1025 is above the maximum of 1024"),
        "{problem}"
    );
}

#[test]
fn an_intents_tool_has_a_name_that_models_take() {
    let named = |intent: &str| {
        let mut desk = desk();
        let intents = &mut desk["apps"][1]["interop"]["intents"];
        let price = intents["listensFor"]["GetPrice"].take();
        intents["listensFor"] = json!({ intent: price });
        desk["apps"][0]["agent"]["tools"] = json!([]);
        desk.to_string()
    };
    let longest = Limit::ToolNameLength.max() - "acme-prices__".len();
    assert!(parse(named(&"x".repeat(longest)).as_bytes(), &local()).is_ok());
    for bad in ["x".repeat(longest + 1), "acme.GetPrice".to_owned()] {
        let found = issues(&named(&bad));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].problem.contains("which models do not take"),
            "{found:?}"
        );
    }
}
