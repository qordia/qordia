//! Properties of resolution: precedence, the shape of what it gives, and aliases.

use std::collections::BTreeMap;

use proptest::prelude::*;
use qordia_theme::{Mode, SystemLook, ThemePackage, TokenTree};
use qordia_types::theme_contract::TOKENS;
use serde_json::{Value, json};

use crate::support::{Files, over_default, tree};

fn number(value: i64) -> Value {
    json!({ "$type": "number", "$value": value })
}

fn package(value: Option<i64>) -> ThemePackage {
    let files = Files::default_theme();
    let files = match value {
        Some(value) => files.edit("tokens/base.tokens.json", |t| {
            t["p"] = json!({ "x": number(value) });
        }),
        None => files,
    };
    files.load().unwrap()
}

fn layer(value: Option<i64>) -> Option<TokenTree> {
    value.map(|value| tree(&json!({ "p": { "x": number(value) } })))
}

/// An object of `members`.
fn object(members: BTreeMap<&str, Value>) -> Value {
    Value::Object(
        members
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect(),
    )
}

/// A token document over a few names, nested at most three deep, every token a number.
fn document() -> impl Strategy<Value = Value> {
    let leaf = (0_i64..9).prop_map(number);
    let node = leaf.prop_recursive(3, 12, 3, |inner| {
        prop::collection::btree_map(prop::sample::select(vec!["a", "b", "c"]), inner, 1..3)
            .prop_map(object)
    });
    prop::collection::btree_map(prop::sample::select(vec!["q", "r"]), node, 0..3).prop_map(object)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(if cfg!(miri) { 1 } else { 64 }))]

    #[test]
    fn the_highest_layer_with_a_token_wins(
        values in (any::<Option<i8>>(), any::<Option<i8>>(), any::<Option<i8>>()),
        mode in prop::sample::select(Mode::ALL.to_vec()),
    ) {
        let (theme, desk, team) = (values.0.map(i64::from), values.1.map(i64::from), values.2.map(i64::from));
        let (theme_package, desk_tree, team_tree) = (package(theme), layer(desk), layer(team));
        let look = SystemLook::default();
        let resolved = over_default(Some(&theme_package), desk_tree.as_ref(), team_tree.as_ref(), mode, &look).unwrap();
        let expected = team.or(desk).or(theme).map(|v| v.to_string());
        prop_assert_eq!(resolved.tokens().get("p.x").cloned(), expected);
    }

    #[test]
    fn merged_layers_give_every_contract_token_and_no_token_inside_another(
        desk in document(),
        team in document(),
    ) {
        let (desk, team) = (tree(&desk), tree(&team));
        let look = SystemLook::default();
        let tokens = over_default(None, Some(&desk), Some(&team), Mode::Light, &look).unwrap().tokens();
        for token in TOKENS {
            prop_assert!(tokens.contains_key(token.path), "{}", token.path);
        }
        let paths: Vec<&String> = tokens.keys().collect();
        for pair in paths.windows(2) {
            if let [before, after] = pair {
                prop_assert!(!after.starts_with(&format!("{before}.")), "{before} holds {after}");
            }
        }
    }

    #[test]
    fn no_alias_survives_and_only_loops_are_refused(targets in prop::collection::vec(prop::option::of(0_usize..6), 6)) {
        let tokens: BTreeMap<String, Value> = targets
            .iter()
            .enumerate()
            .map(|(n, target)| {
                let value = target.map_or_else(|| json!(n), |t| json!(format!("{{t{t}}}")));
                (format!("t{n}"), json!({ "$type": "number", "$value": value }))
            })
            .collect();
        let desk = tree(&Value::Object(tokens.into_iter().collect()));
        let resolved = over_default(None, Some(&desk), None, Mode::Dark, &SystemLook::default());
        prop_assert_eq!(resolved.is_ok(), !loops(&targets));
        if let Ok(resolved) = resolved {
            let aliased = resolved.tokens().into_values().find(|css| css.contains('{'));
            prop_assert_eq!(aliased, None);
        }
    }
}

/// Whether following the aliases `targets` from some token never reaches a value: past as many
/// steps as there are tokens, it must be going round.
fn loops(targets: &[Option<usize>]) -> bool {
    (0..targets.len()).any(|start| {
        let mut at = Some(start);
        for _ in 0..=targets.len() {
            at = at.and_then(|n| targets.get(n).copied().flatten());
        }
        at.is_some()
    })
}
