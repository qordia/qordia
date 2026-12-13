use serde_json::{Value as Json, json};

use super::*;

fn parse(document: &Json) -> TokenTree {
    TokenTree::parse(document, "t.tokens.json").unwrap()
}

fn problems(document: &Json) -> Vec<String> {
    crate::lines(
        TokenTree::parse(document, "t.tokens.json")
            .unwrap_err()
            .issues(),
    )
}

fn paths(tree: &TokenTree) -> Vec<&str> {
    tree.tokens.keys().map(String::as_str).collect()
}

#[test]
fn documents_flatten_to_paths() {
    let tree = parse(&json!({
        "$schema": "https://example.com/tokens.json",
        "color": {
            "$type": "color", "$description": "colours", "$extensions": { "x": 1 },
            "brand": { "$value": 1, "$deprecated": "use accent" },
            "accent": { "$root": { "$value": 2 }, "light": { "$value": 3, "$type": "number" } }
        },
        "size": { "$value": 4 }
    }));
    assert_eq!(
        paths(&tree),
        [
            "color.accent.$root",
            "color.accent.light",
            "color.brand",
            "size"
        ]
    );
    assert_eq!(
        tree.groups.get("color").and_then(|g| g.kind),
        Some(TokenType::Color)
    );
    assert_eq!(
        tree.tokens.get("color.accent.light").and_then(|t| t.kind),
        Some(TokenType::Number)
    );
    assert_eq!(
        tree.group_type("color.accent.light"),
        Some(TokenType::Color)
    );
    assert_eq!(tree.group_type("size"), None);
}

#[test]
fn what_the_format_forbids_is_reported() {
    let found = problems(&json!({
        "a.b": { "$value": 1 },
        "{c}": { "$value": 1 },
        "d": 5,
        "e": { "$value": 1, "f": { "$value": 2 } },
        "g": { "$type": "colour", "$extends": "{h}" },
        "h": { "$root": 3, "$wrong": 1, "$description": 5, "$deprecated": [] },
        "$extends": "{g}"
    }));
    let expected = [
        "t.tokens.json.$extends: the format has no `$extends` here",
        "t.tokens.json#a.b: `a.b` is not a token name",
        "t.tokens.json#d: it is neither a token nor a group",
        "t.tokens.json#e.f: the format has no `f` here",
        "t.tokens.json#g.$type: \"colour\" is not a token type",
        "t.tokens.json#h.$deprecated: `$deprecated` has the wrong type",
        "t.tokens.json#h.$description: `$description` has the wrong type",
        "t.tokens.json#h.$wrong: the format has no `$wrong` here",
        "t.tokens.json#h.$root: it is neither a token nor a group",
        "t.tokens.json#{c}: `{c}` is not a token name",
    ];
    for problem in expected {
        assert!(
            found.iter().any(|f| f == problem),
            "{problem} not in {found:#?}"
        );
    }
    assert!(
        problems(&json!([1]))
            .iter()
            .any(|p| p.contains("a JSON object"))
    );
}

#[test]
fn json_pointers_in_values_are_refused() {
    let found = problems(&json!({ "a": { "$value": { "x": { "$ref": "#/b" } } } }));
    assert_eq!(
        found,
        ["t.tokens.json#a.$value: a `$ref` inside a token's value is not supported"]
    );
}

#[test]
fn groups_nest_at_most_token_depth_deep() {
    let mut deep = json!({ "$value": 1 });
    for _ in 0..Limit::TokenDepth.max() {
        deep = json!({ "g": deep });
    }
    assert_eq!(parse(&deep).tokens.len(), 1);
    let found = problems(&json!({ "g": deep }));
    assert_eq!(found.len(), 1);
    assert!(found.iter().all(|p| p.contains("token_depth")), "{found:?}");
}

#[test]
#[cfg_attr(
    miri,
    ignore = "thousands of tokens, slow under Miri; the test step runs it"
)]
fn documents_hold_at_most_theme_tokens_tokens() {
    let max = Limit::ThemeTokens.max();
    let many = |count: usize| {
        let tokens = (0..count).map(|n| (format!("t{n}"), json!({ "$value": n })));
        Json::Object(tokens.collect())
    };
    assert_eq!(parse(&many(max)).tokens.len(), max);
    assert!(
        problems(&many(max + 1))
            .iter()
            .any(|p| p.contains("theme_tokens"))
    );
}

#[test]
fn a_later_token_replaces_a_group_and_a_later_group_a_token() {
    let mut tree = parse(&json!({
        "a": { "$type": "number", "b": { "$value": 1 }, "c": { "d": { "$value": 2 } } },
        "e": { "$value": 3 },
        "a-b": { "$value": 4 }
    }));
    tree.merge(&parse(
        &json!({ "a": { "$value": 5 }, "e": { "f": { "$value": 6 } } }),
    ));
    assert_eq!(paths(&tree), ["a", "a-b", "e.f"]);
    assert!(!tree.groups.contains_key("a.c") && !tree.groups.contains_key("a"));
    tree.merge(&parse(
        &json!({ "a": { "$type": "color", "x": { "$value": 7 } } }),
    ));
    assert_eq!(paths(&tree), ["a-b", "a.x", "e.f"]);
    assert_eq!(
        tree.groups.get("a").and_then(|g| g.kind),
        Some(TokenType::Color)
    );
}

#[test]
fn later_groups_keep_the_type_and_extends_they_leave_out() {
    let mut tree =
        parse(&json!({ "g": { "$type": "number", "$extends": "{h}", "x": { "$value": 1 } } }));
    tree.merge(&parse(&json!({ "g": { "y": { "$value": 2 } } })));
    let group = tree.groups.get("g").unwrap();
    assert_eq!(
        (group.kind, group.extends.as_deref()),
        (Some(TokenType::Number), Some("h"))
    );
    assert_eq!(paths(&tree), ["g.x", "g.y"]);
}

#[test]
fn names_and_places() {
    assert!(is_name("acid green") && is_name("é") && is_name("a-b_c"));
    for bad in ["", "$a", "a.b", "a{", "}", "a\nb"] {
        assert!(!is_name(bad), "{bad:?}");
    }
    assert_eq!(join("", "a"), "a");
    assert_eq!(join("a", "b"), "a.b");
    assert_eq!(place("theme.overrides", "a.b"), "theme.overrides.a.b");
    assert_eq!(place("x/T.JSON", "a"), "x/T.JSON#a");
    assert_eq!(place("t.json", ""), "t.json");
    assert_eq!(place("light mode", "a"), "light mode#a");
}

#[test]
#[cfg_attr(
    miri,
    ignore = "thousands of tokens, slow under Miri; the test step runs it"
)]
fn documents_hold_at_most_theme_tokens_groups() {
    let max = Limit::ThemeTokens.max();
    // The token sorts first, so it is walked last: no group past the limit may hide it.
    let many = |count: usize| {
        let groups = (0..count).map(|n| (format!("g{n}"), json!({})));
        let token = ("0".to_owned(), json!({ "t": { "$value": 1 } }));
        Json::Object(groups.chain([token]).collect())
    };
    assert_eq!(parse(&many(max - 1)).groups.len(), max + 1);
    let found = problems(&many(max));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found.iter().all(|p| p.contains("theme_tokens")),
        "{found:?}"
    );
}
