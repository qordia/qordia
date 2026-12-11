use qordia_theme::{Layers, css_variable, stylesheet};
use qordia_types::theme_contract::TOKENS;
use serde_json::json;

use crate::support::{DEFAULT, Files};

/// The rule under the media query `query`.
fn under<'a>(css: &'a str, query: &str) -> &'a str {
    let start = format!("{query} {{\n    :root {{\n");
    css.split("  @media ")
        .find_map(|block| block.strip_prefix(&start))
        .unwrap_or_else(|| panic!("no rule for {query} in {css}"))
}

#[test]
fn a_stylesheet_gives_the_light_tokens_then_what_differs_by_media_query() {
    let css = stylesheet(&Layers::new(&DEFAULT)).unwrap();
    assert!(css.starts_with("@layer qordia.defaults {\n  :root {\n"));
    assert!(css.ends_with("  }\n}\n"));
    for token in TOKENS {
        let declared = format!("\n    {}: ", css_variable(token.path));
        assert!(css.contains(&declared), "{} not on :root", token.path);
    }
    assert!(css.contains("    --q-color-surface: #ffffff;\n"));

    let dark = under(&css, "(prefers-color-scheme: dark)");
    assert!(dark.contains("      --q-color-surface: #"));
    assert!(!dark.contains("--q-space-md"));
    let forced = under(&css, "(forced-colors: active)");
    assert!(forced.contains("      --q-color-surface: Canvas;\n"));
    assert!(!forced.contains("--q-font-"));
    let still = under(&css, "(prefers-reduced-motion: reduce)");
    assert_eq!(
        still,
        "      --q-motion-duration-fast: 0ms;\n      --q-motion-duration-normal: 0ms;\n    }\n  }\n}\n"
    );
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn a_mix_of_media_queries_gets_what_its_own_case_resolves_to() {
    let time = |ms: i64| json!({ "duration": { "$type": "duration", "fast": { "$value": { "value": ms, "unit": "ms" } } } });
    let space = |px: i64| json!({ "$type": "dimension", "md": { "$value": { "value": px, "unit": "px" } } });
    let brand = Files::default_theme()
        .edit("default.resolver.json", |r| {
            r["modifiers"]["mode"]["contexts"]["high-contrast"] =
                json!([{ "$ref": "tokens/contrast.tokens.json" }]);
        })
        .set(
            "tokens/contrast.tokens.json",
            json!({ "space": space(12) }).to_string(),
        )
        .edit("tokens/light.tokens.json", |t| t["motion"] = time(0))
        .edit("tokens/dark.tokens.json", |t| {
            t["space"] = space(20);
            t["motion"] = time(150);
        })
        .load()
        .unwrap();
    let layers = Layers {
        package: Some(&brand),
        ..Layers::new(&DEFAULT)
    };
    let css = stylesheet(&layers).unwrap();
    // High contrast gives 12px, as light does, on a dark system too, where dark gives 20px.
    let forced_dark = under(
        &css,
        "(prefers-color-scheme: dark) and (forced-colors: active)",
    );
    assert!(forced_dark.contains("      --q-space-md: 12px;\n"), "{css}");
    // Less motion makes dark's 150ms 0ms, though light's is 0ms already.
    let still_dark = under(
        &css,
        "(prefers-color-scheme: dark) and (prefers-reduced-motion: reduce)",
    );
    assert!(
        still_dark.contains("      --q-motion-duration-fast: 0ms;\n"),
        "{css}"
    );
}
