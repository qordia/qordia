use serde_json::{Value as Json, json};

use super::*;
use crate::value::TokenType;

fn extended(document: &Json) -> (TokenTree, Vec<String>) {
    let mut tree = TokenTree::parse(document, "t").unwrap();
    let mut issues = Issues::default();
    extend(&mut tree, "t", &mut issues);
    (tree, crate::lines(&issues.into_vec()))
}

fn value(tree: &TokenTree, path: &str) -> Option<Json> {
    tree.tokens.get(path).map(|token| token.value.clone())
}

#[test]
fn a_group_takes_what_it_lacks_of_the_group_it_extends() {
    let (tree, problems) = extended(&json!({
        "base": {
            "$type": "dimension",
            "pad": { "$value": 1 }, "gap": { "$value": 2 },
            "inner": { "$type": "number", "x": { "$value": 3 } },
            "accent": { "$root": { "$value": 4 } }
        },
        "button": { "$extends": "{base}", "pad": { "$value": 9 }, "inner": { "y": { "$value": 5 } } }
    }));
    assert_eq!(problems, Vec::<String>::new());
    assert_eq!(value(&tree, "button.pad"), Some(json!(9)));
    assert_eq!(value(&tree, "button.gap"), Some(json!(2)));
    assert_eq!(value(&tree, "button.inner.x"), Some(json!(3)));
    assert_eq!(value(&tree, "button.inner.y"), Some(json!(5)));
    assert_eq!(value(&tree, "button.accent.$root"), Some(json!(4)));
    assert_eq!(
        tree.groups.get("button").and_then(|g| g.kind),
        Some(TokenType::Dimension)
    );
    assert_eq!(
        tree.groups.get("button.inner").and_then(|g| g.kind),
        Some(TokenType::Number)
    );
}

#[test]
fn a_local_token_shadows_a_group_it_would_take() {
    let (tree, _) = extended(&json!({
        "base": { "inner": { "x": { "$value": 1 } } },
        "button": { "$extends": "{base}", "inner": { "$value": 2 } }
    }));
    assert_eq!(value(&tree, "button.inner"), Some(json!(2)));
    assert_eq!(value(&tree, "button.inner.x"), None);
}

#[test]
fn inner_groups_extend_first_and_chains_apply_in_order() {
    let (tree, problems) = extended(&json!({
        "a": { "x": { "$value": "a" } },
        "b": { "$extends": "{a}", "y": { "$value": "b" } },
        "c": { "$extends": "{b}", "s": { "$extends": "{d}" } },
        "d": { "z": { "$value": "d" } }
    }));
    assert_eq!(problems, Vec::<String>::new());
    assert_eq!(value(&tree, "c.x"), Some(json!("a")));
    assert_eq!(value(&tree, "c.y"), Some(json!("b")));
    assert_eq!(value(&tree, "c.s.z"), Some(json!("d")));
}

#[test]
fn a_group_takes_its_target_after_what_fills_the_target() {
    // `B.inner` gets `x` from `B` extending `C`, whatever the extending group is called.
    for name in ["a", "z"] {
        let (tree, problems) = extended(&json!({
            "C": { "inner": { "x": { "$value": 1 } } },
            "B": { "$extends": "{C}", "inner": { "y": { "$value": 2 } } },
            name: { "$extends": "{B.inner}" }
        }));
        assert_eq!(problems, Vec::<String>::new());
        assert_eq!(value(&tree, &format!("{name}.x")), Some(json!(1)), "{name}");
        assert_eq!(value(&tree, &format!("{name}.y")), Some(json!(2)), "{name}");
    }
}

#[test]
fn a_group_inside_wins_over_the_group_around_it() {
    let (tree, problems) = extended(&json!({
        "q": { "a": { "x": { "$value": "q" } } },
        "p": { "$extends": "{q}", "a": { "$extends": "{p.b}" }, "b": { "x": { "$value": "b" } } }
    }));
    assert_eq!(problems, Vec::<String>::new());
    assert_eq!(value(&tree, "p.a.x"), Some(json!("b")));
}

#[test]
fn a_long_chain_applies_from_its_end() {
    let length = if cfg!(miri) { 16 } else { 2000 };
    let mut groups: serde_json::Map<String, Json> = (0..length)
        .map(|n| {
            (
                format!("g{n:04}"),
                json!({ "$extends": format!("{{g{:04}}}", n + 1) }),
            )
        })
        .collect();
    groups.insert(format!("g{length:04}"), json!({ "end": { "$value": 1 } }));
    let (tree, problems) = extended(&Json::Object(groups));
    assert_eq!(problems, Vec::<String>::new());
    assert_eq!(value(&tree, "g0000.end"), Some(json!(1)));
}

#[test]
fn loops_and_wrong_targets_are_reported() {
    let (_, problems) = extended(&json!({
        "a": { "$extends": "{b}", "x": { "$value": 1 } },
        "b": { "$extends": "{a}", "y": { "$value": 1 } },
        "c": { "inner": { "$extends": "{c}" }, "t": { "$value": 1 } },
        "d": { "$extends": "{d.inner}", "inner": { "q": { "$value": 1 } } },
        "e": { "$extends": "{a.x}" },
        "f": { "$extends": "{nowhere}" }
    }));
    let expected = [
        "t#c.inner.$extends: `{c}` names a group around it or inside it",
        "t#d.$extends: `{d.inner}` names a group around it or inside it",
        "t#e.$extends: `{a.x}` names a token",
        "t#f.$extends: `{nowhere}` names nothing",
        "t#a.$extends: extending `{b}` leads back to it",
        "t#b.$extends: extending `{a}` leads back to it",
    ];
    for problem in expected {
        assert!(
            problems.iter().any(|p| p == problem),
            "{problem} not in {problems:#?}"
        );
    }
    assert_eq!(problems.len(), expected.len());
}

#[test]
#[cfg_attr(
    miri,
    ignore = "thousands of tokens, slow under Miri; the test step runs it"
)]
fn extending_stops_at_theme_tokens() {
    let tokens =
        (0..=Limit::ThemeTokens.max() / 2).map(|n| (format!("t{n}"), json!({ "$value": n })));
    let base = Json::Object(tokens.collect());
    // The second copy is never made: the first takes the tree past the limit.
    let (tree, problems) = extended(&json!({
        "base": base,
        "a": { "$extends": "{base}" },
        "b": { "$extends": "{base}" }
    }));
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems.iter().all(|p| p.contains("theme_tokens")));
    assert!(tree.tokens.len() <= 2 * (Limit::ThemeTokens.max() / 2 + 1));
}
