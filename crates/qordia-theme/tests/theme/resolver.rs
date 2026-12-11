//! A theme's resolver document, of the design tokens Resolver format 2025.10.

use qordia_core::Limit;
use qordia_theme::{Mode, SystemLook, ThemePackage};
use serde_json::{Value, json};

use crate::support::{Files, has, over_default};

const RESOLVER: &str = "default.resolver.json";

fn with_resolver(resolver: &Value) -> Files {
    Files::default_theme().set(RESOLVER, resolver.to_string())
}

fn number(value: i64) -> Value {
    json!({ "n": { "$type": "number", "$value": value } })
}

/// The value of `n` the theme gives in `mode`, over the default theme.
fn n(theme: &ThemePackage, mode: Mode) -> String {
    let resolved = over_default(Some(theme), None, None, mode, &SystemLook::default()).unwrap();
    resolved.tokens().get("n").cloned().unwrap_or_default()
}

#[test]
fn sets_and_modes_merge_in_resolution_order() {
    let theme = with_resolver(&json!({
        "version": "2025.10",
        "sets": {
            "base": { "sources": [number(1)] },
            "both": { "sources": [{ "$ref": "#/sets/base" }, number(2)] }
        },
        "modifiers": {
            "density": { "contexts": { "roomy": [number(3)], "tight": [number(4)] }, "default": "tight" },
            "MODE": { "contexts": { "Light": [], "DARK": [number(5)] } }
        },
        "resolutionOrder": [
            { "$ref": "#/sets/both" },
            { "$ref": "#/modifiers/density" },
            { "$ref": "#/modifiers/MODE" },
            { "type": "set", "name": "late", "sources": [] }
        ]
    }))
    .load()
    .unwrap();
    assert_eq!(n(&theme, Mode::Light), "4");
    assert_eq!(n(&theme, Mode::Dark), "5");
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn a_ref_s_other_entries_replace_the_file_s_top_entries() {
    let theme = Files::default_theme()
        .set("tokens/extra.json", json!({ "n": { "$type": "number", "$value": 1 }, "m": { "$type": "number", "$value": 1 } }).to_string())
        .edit(RESOLVER, |r| {
            r["sets"]["base"]["sources"]
                .as_array_mut()
                .unwrap()
                .push(json!({ "$ref": "tokens/extra.json", "n": { "$type": "number", "$value": 7 } }));
        })
        .load()
        .unwrap();
    assert_eq!(n(&theme, Mode::Light), "7");
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn inline_modifiers_and_paths_from_the_resolver_s_folder_work() {
    let theme = Files::default_theme()
        .edit("qordia-theme.json", |m| {
            m["tokens"] = json!("r/theme.resolver.json");
        })
        .set(
            "r/theme.resolver.json",
            json!({
                "version": "2025.10",
                "resolutionOrder": [
                    { "$ref": "../tokens/base.tokens.json" },
                    { "type": "modifier", "name": "mode", "contexts": {
                        "light": [{ "$ref": "../tokens/light.tokens.json" }],
                        "dark": [{ "$ref": "../tokens/dark.tokens.json" }, number(9)]
                    } }
                ]
            })
            .to_string(),
        );
    let problems = theme.problems();
    has(&problems, "resolutionOrder[0]: it is not a set or modifier");
    let fixed = theme.edit("r/theme.resolver.json", |r| {
        r["resolutionOrder"][0] = json!({ "type": "set", "name": "base", "sources": [{ "$ref": "../tokens/base.tokens.json" }] });
    });
    assert_eq!(n(&fixed.load().unwrap(), Mode::Dark), "9");
}

#[test]
fn a_resolver_needs_a_mode_with_light_and_dark() {
    let no_mode = json!({ "version": "2025.10", "resolutionOrder": [] });
    has(
        &with_resolver(&no_mode).problems(),
        "default.resolver.json: it has no mode with light and dark",
    );
    let no_dark = json!({
        "version": "2025.10",
        "modifiers": { "mode": { "contexts": { "light": [] } } },
        "resolutionOrder": [{ "$ref": "#/modifiers/mode" }]
    });
    has(
        &with_resolver(&no_dark).problems(),
        "it has no mode with light and dark",
    );
}

#[test]
fn other_modifiers_need_a_default_that_is_one_of_their_contexts() {
    let problems = with_resolver(&json!({
        "version": "2025.10",
        "modifiers": {
            "mode": { "contexts": { "light": [], "dark": [] }, "default": "dim" },
            "density": { "contexts": { "tight": [] } }
        },
        "resolutionOrder": [{ "$ref": "#/modifiers/mode" }, { "$ref": "#/modifiers/density" }]
    }))
    .problems();
    has(
        &problems,
        "default.resolver.json#modifiers.mode.default: it is not one of the modifier's contexts",
    );
    has(
        &problems,
        "default.resolver.json#modifiers.density: it has no default",
    );
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn what_the_resolver_format_does_not_allow_is_reported() {
    let cases = [
        (
            json!({ "version": "2024", "resolutionOrder": [] }),
            "it is not a resolver document",
        ),
        (
            json!({ "version": "2025.10" }),
            "#resolutionOrder: it is missing",
        ),
        (
            json!({ "version": "2025.10", "resolutionOrder": [], "extra": 1 }),
            "the resolver format has no such field",
        ),
        (
            json!({ "version": "2025.10", "resolutionOrder": [{ "$ref": "#/sets/none" }] }),
            "it is not a set or modifier",
        ),
    ];
    for (resolver, problem) in cases {
        has(&with_resolver(&resolver).problems(), problem);
    }
    let bad_sources = |source: Value| {
        Files::default_theme()
            .edit(RESOLVER, |r| r["sets"]["base"]["sources"] = json!([source]))
            .problems()
    };
    has(
        &bad_sources(json!({ "$ref": "tokens/light.tokens.json#/color" })),
        "a source refers to a token file or to `#/sets/<name>`",
    );
    has(
        &bad_sources(json!({ "$ref": "#/modifiers/mode" })),
        "a source refers to a token file",
    );
    has(
        &bad_sources(json!({ "$ref": "#/sets/missing" })),
        "`#/sets/missing` names no set",
    );
    has(
        &bad_sources(json!({ "$ref": "../../out.json" })),
        "leads outside the theme",
    );
    has(&bad_sources(json!(5)), "a token document is a JSON object");
    let no_sources = Files::default_theme().edit(RESOLVER, |r| r["sets"]["base"] = json!({}));
    has(
        &no_sources.problems(),
        "a set or context has no list of sources",
    );
}

#[test]
fn a_set_that_includes_itself_stops_at_resolver_entries() {
    let looped = Files::default_theme().edit(RESOLVER, |r| {
        r["sets"]["base"]["sources"] = json!([{ "$ref": "#/sets/base" }]);
    });
    has(&looped.problems(), "resolver_entries");
    let order = vec![json!({ "$ref": "#/sets/base" }); Limit::ResolverEntries.max() + 1];
    let long = Files::default_theme().edit(RESOLVER, |r| r["resolutionOrder"] = json!(order));
    has(&long.problems(), "#resolutionOrder: resolver_entries");
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn a_set_holds_at_most_resolver_entries_sources() {
    let max = Limit::ResolverEntries.max();
    let sources = |count: usize| json!(vec![json!({}); count]);
    let within = Files::default_theme().edit(RESOLVER, |r| {
        r["sets"]["base"]["sources"] = sources(max - 1);
        r["sets"]["base"]["sources"]
            .as_array_mut()
            .unwrap()
            .push(json!({ "$ref": "tokens/base.tokens.json" }));
    });
    assert!(within.load().is_ok(), "{:?}", within.load().err());
    let over = Files::default_theme().edit(RESOLVER, |r| {
        r["sets"]["base"]["sources"] = sources(max + 1);
    });
    has(&over.problems(), "resolver_entries");
}

#[test]
#[cfg_attr(
    miri,
    ignore = "thousands of tokens, slow under Miri; the test step runs it"
)]
fn a_mode_holds_at_most_theme_tokens_tokens_merged() {
    let half = Limit::ThemeTokens.max() / 2 + 1;
    let tokens = |prefix: &str| {
        let tokens = (0..half).map(|n| {
            (
                format!("{prefix}{n}"),
                json!({ "$type": "number", "$value": n }),
            )
        });
        Value::Object(tokens.collect()).to_string()
    };
    let theme = Files::default_theme()
        .set("tokens/a.json", tokens("a"))
        .set("tokens/b.json", tokens("b"))
        .edit(RESOLVER, |r| {
            let sources = r["sets"]["base"]["sources"].as_array_mut().unwrap();
            sources.extend([
                json!({ "$ref": "tokens/a.json" }),
                json!({ "$ref": "tokens/b.json" }),
            ]);
        });
    has(&theme.problems(), "default.resolver.json: theme_tokens");
}
