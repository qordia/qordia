use serde_json::{Value as Json, json};

use super::*;

fn settle_all(document: &Json) -> (BTreeMap<String, Settled>, Vec<String>) {
    let tree = TokenTree::parse(document, "t").unwrap();
    let mut issues = Issues::default();
    let settled = settle(&tree, "t", &mut issues);
    (settled, crate::lines(&issues.into_vec()))
}

#[test]
fn aliases_name_whole_tokens() {
    assert_eq!(alias("{color.text}"), Some("color.text"));
    for not in ["color.text", "{}", "{a", "a}", " {a}"] {
        assert_eq!(alias(not), None, "{not}");
    }
}

#[test]
fn chains_resolve_to_values_and_types() {
    let (settled, problems) = settle_all(&json!({
        "n": { "$type": "number", "one": { "$value": 1 } },
        "c": { "$type": "color", "a": { "$value": "{n.one}" }, "b": { "$value": "{c.a}" } },
        "b": { "$type": "border", "x": { "$value": { "width": "{n.one}", "list": ["{c.b}"] } } }
    }));
    assert_eq!(problems, Vec::<String>::new());
    let token = |path: &str| settled.get(path).unwrap();
    // A whole alias takes the type of the token it names before its group's.
    assert_eq!(
        (token("c.a").kind, &token("c.a").value),
        (TokenType::Number, &json!(1))
    );
    assert_eq!(token("c.b").kind, TokenType::Number);
    assert_eq!(token("b.x").value, json!({ "width": 1, "list": [1] }));
    assert_eq!(token("b.x").kind, TokenType::Border);
}

#[test]
fn a_token_s_own_type_wins() {
    let (settled, _) = settle_all(&json!({
        "a": { "$value": 1, "$type": "number" },
        "b": { "$value": "{a}", "$type": "fontWeight" }
    }));
    assert_eq!(
        settled.get("b").map(|s| s.kind),
        Some(TokenType::FontWeight)
    );
}

#[test]
fn loops_missing_tokens_groups_and_untyped_tokens_are_reported() {
    let (settled, problems) = settle_all(&json!({
        "loop": { "$type": "number", "a": { "$value": "{loop.b}" }, "b": { "$value": "{loop.a}" } },
        "self": { "$value": "{self}", "$type": "number" },
        "gone": { "$value": "{nowhere}", "$type": "number" },
        "grp": { "$value": "{loop}", "$type": "number" },
        "plain": { "$value": 1 },
        "after": { "$value": "{loop.a}", "$type": "number" },
        "ok": { "$value": 2, "$type": "number" }
    }));
    assert_eq!(settled.keys().collect::<Vec<_>>(), ["ok"]);
    let mut problems = problems;
    problems.sort();
    assert_eq!(
        problems,
        [
            "t#gone: `{nowhere}` names nothing",
            "t#grp: `{loop}` names a group",
            "t#loop.b: its alias `{loop.a}` leads back to it",
            "t#plain: it has no type",
            "t#self: its alias `{self}` leads back to it",
        ]
    );
}

#[test]
fn chains_longer_than_alias_chain_are_reported() {
    let chain = |length: usize| {
        let mut tokens = serde_json::Map::new();
        tokens.insert("t0".to_owned(), json!({ "$value": 0, "$type": "number" }));
        for n in 1..length {
            tokens.insert(
                format!("t{n}"),
                json!({ "$value": format!("{{t{}}}", n - 1) }),
            );
        }
        Json::Object(tokens)
    };
    // A chain of n tokens follows n - 1 aliases to its value.
    let max = Limit::AliasChain.max();
    let (settled, problems) = settle_all(&chain(max + 1));
    assert_eq!((settled.len(), problems.len()), (max + 1, 0));
    let (_, problems) = settle_all(&chain(max + 2));
    assert_eq!(problems.len(), 1);
    assert!(
        problems.iter().all(|p| p.contains("more than 32 deep")),
        "{problems:?}"
    );
}

#[test]
fn a_token_with_many_aliases_settles_them_all() {
    let stops: Vec<Json> = (0..40).map(|n| json!(format!("{{c{n}}}"))).collect();
    let mut tokens = serde_json::Map::new();
    for n in 0..40 {
        tokens.insert(format!("c{n}"), json!({ "$value": n, "$type": "number" }));
    }
    tokens.insert(
        "all".to_owned(),
        json!({ "$value": stops, "$type": "gradient" }),
    );
    let (settled, problems) = settle_all(&Json::Object(tokens));
    assert_eq!(problems, Vec::<String>::new());
    assert_eq!(
        settled.get("all").map(|s| s.value.clone()),
        Some(json!((0..40).collect::<Vec<_>>()))
    );
}

#[test]
fn extends_names_a_group_as_an_alias() {
    let mut issues = Issues::default();
    assert_eq!(
        target(&json!("{a.b}"), "g", &mut issues).as_deref(),
        Some("a.b")
    );
    assert_eq!(target(&json!("a.b"), "g", &mut issues), None);
    assert_eq!(issues.into_vec().len(), 1);
}

#[test]
fn a_value_cannot_grow_past_theme_tokens_values_by_its_aliases() {
    // Each level holds 100 aliases of the one below: 1, 101, then 10 001 values.
    let level =
        |below: &str| json!({ "$type": "shadow", "$value": vec![format!("{{{below}}}"); 100] });
    let (settled, problems) = settle_all(&json!({
        "c": { "$type": "number", "$value": 1 },
        "b": level("c"),
        "a": level("b")
    }));
    assert!(settled.contains_key("b") && !settled.contains_key("a"));
    assert_eq!(
        problems,
        ["t#a: with its aliases replaced, it holds more than 4096 values"]
    );
}

#[test]
fn a_value_holds_at_most_theme_tokens_values() {
    let max = Limit::ThemeTokens.max();
    let value = |count: usize| json!({ "$type": "shadow", "$value": vec![0; count - 1] });
    assert!(TokenTree::parse(&json!({ "a": value(max) }), "t").is_ok());
    let error = TokenTree::parse(&json!({ "a": value(max + 1) }), "t").unwrap_err();
    let problems: Vec<String> = error.issues().iter().map(|i| i.problem.clone()).collect();
    assert_eq!(problems, ["it holds more than 4096 values"]);
}
