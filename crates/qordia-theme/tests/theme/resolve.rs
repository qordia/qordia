//! Resolving the desk's theme: its layers, and what the system asks for.

use qordia_theme::{
    Mode, Resolved, Srgb8, SystemLook, ThemePackage, TokenTree, css_property, css_variable,
};
use serde_json::json;

use crate::support::{Files, has, lines, over_default, rgb, tree};

fn resolved(
    package: Option<&ThemePackage>,
    desk: Option<&TokenTree>,
    team: Option<&TokenTree>,
    mode: Mode,
    look: &SystemLook,
) -> Resolved {
    over_default(package, desk, team, mode, look).unwrap()
}

fn token(resolved: &Resolved, path: &str) -> String {
    resolved.tokens().get(path).cloned().unwrap_or_default()
}

fn brand() -> ThemePackage {
    Files::default_theme()
        .edit("qordia-theme.json", |m| m["id"] = json!("acme.brand"))
        .edit("tokens/light.tokens.json", |t| {
            t["color"]["accent"] = json!({ "$value": rgb(0x80, 0, 0) });
            t["brand"] = json!({ "$type": "color", "ink": { "$value": rgb(0x11, 0x22, 0x33) } });
        })
        .load()
        .unwrap()
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn each_layer_overrides_the_ones_below() {
    let look = SystemLook::default();
    let brand = brand();
    let desk = tree(
        &json!({ "brand": { "ink": { "$type": "color", "$value": rgb(0, 0, 0x44) } }, "space": { "md": { "$type": "dimension", "$value": { "value": 20, "unit": "px" } } } }),
    );
    let team = tree(
        &json!({ "space": { "md": { "$type": "dimension", "$value": { "value": 30, "unit": "px" } } } }),
    );
    let only_default = resolved(None, None, None, Mode::Light, &look);
    assert_eq!(token(&only_default, "color.accent"), "#0a5bd3");
    let branded = resolved(Some(&brand), None, None, Mode::Light, &look);
    assert_eq!(
        (
            token(&branded, "color.accent"),
            token(&branded, "brand.ink")
        ),
        ("#800000".to_owned(), "#112233".to_owned())
    );
    let desked = resolved(Some(&brand), Some(&desk), None, Mode::Light, &look);
    assert_eq!(
        (token(&desked, "brand.ink"), token(&desked, "space.md")),
        ("#000044".to_owned(), "20px".to_owned())
    );
    let teamed = resolved(Some(&brand), Some(&desk), Some(&team), Mode::Light, &look);
    assert_eq!(token(&teamed, "space.md"), "30px");
    // The brand changed only light mode.
    assert_eq!(
        token(
            &resolved(Some(&brand), None, None, Mode::Dark, &look),
            "color.accent"
        ),
        "#6ea5ff"
    );
}

#[test]
fn an_override_reaches_every_alias_of_the_token() {
    let desk =
        tree(&json!({ "color": { "accent": { "$type": "color", "$value": rgb(0, 0x80, 0) } } }));
    let resolved = resolved(None, Some(&desk), None, Mode::Light, &SystemLook::default());
    assert_eq!(token(&resolved, "color.focus"), "#008000");
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn groups_extend_across_layers() {
    let brand = Files::default_theme()
        .edit("tokens/base.tokens.json", |t| {
            t["button"] =
                json!({ "$type": "dimension", "pad": { "$value": { "value": 4, "unit": "px" } } });
            t["primary"] = json!({ "$extends": "{button}" });
        })
        .load()
        .unwrap();
    let desk = tree(&json!({ "button": { "pad": { "$value": { "value": 8, "unit": "px" } } } }));
    let resolved = resolved(
        Some(&brand),
        Some(&desk),
        None,
        Mode::Light,
        &SystemLook::default(),
    );
    assert_eq!(token(&resolved, "primary.pad"), "8px");
}

#[test]
fn less_motion_makes_every_time_zero() {
    let look = SystemLook {
        reduced_motion: true,
        ..SystemLook::default()
    };
    let resolved = resolved(None, None, None, Mode::Dark, &look);
    assert_eq!(token(&resolved, "motion.duration.fast"), "0ms");
    assert_eq!(token(&resolved, "motion.duration.normal"), "0ms");
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn high_contrast_gives_every_contract_colour_its_system_colour() {
    let brand = Files::default_theme()
        .edit("qordia-theme.json", |m| m["accent"] = json!("system"))
        .load()
        .unwrap();
    let look = SystemLook {
        high_contrast: true,
        accent: vec![Srgb8 {
            red: 0,
            green: 0,
            blue: 0,
        }],
        ..SystemLook::default()
    };
    let resolved = resolved(Some(&brand), None, None, Mode::HighContrast, &look);
    assert_eq!(resolved.mode(), Mode::HighContrast);
    assert_eq!(token(&resolved, "color.surface"), "Canvas");
    assert_eq!(token(&resolved, "color.accent"), "Highlight");
    assert_eq!(token(&resolved, "color.textMuted"), "GrayText");
    assert_eq!(resolved.srgb("chrome.titleBar.background"), None);
    assert_eq!(token(&resolved, "space.md"), "12px");
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn more_contrast_keeps_the_themes_own_colours() {
    let more = SystemLook {
        dark: true,
        more_contrast: true,
        ..SystemLook::default()
    };
    let dark = resolved(None, None, None, Mode::Dark, &more);
    let plain = resolved(None, None, None, Mode::HighContrast, &more);
    assert_eq!(plain.mode(), Mode::HighContrast);
    assert_eq!(
        token(&plain, "color.surface"),
        token(&dark, "color.surface")
    );
    let own = Files::default_theme()
        .set(
            "tokens/hc.tokens.json",
            r#"{ "color": { "$type": "color", "surface": { "$value": { "colorSpace": "srgb", "components": [0, 0, 0] } } } }"#,
        )
        .edit("default.resolver.json", |r| {
            r["modifiers"]["mode"]["contexts"]["high-contrast"] = json!([
                { "$ref": "tokens/dark.tokens.json" },
                { "$ref": "tokens/hc.tokens.json" }
            ]);
        })
        .load()
        .unwrap();
    let own = resolved(Some(&own), None, None, Mode::HighContrast, &more);
    assert_eq!(own.srgb("color.surface"), Some(Srgb8::BLACK));
    // The system's accent too, as no colour of the system's replaces it.
    let follows = Files::default_theme()
        .edit("qordia-theme.json", |m| m["accent"] = json!("system"))
        .load()
        .unwrap();
    let accented = SystemLook {
        more_contrast: true,
        accent: vec![Srgb8 {
            red: 0x00,
            green: 0x50,
            blue: 0xa0,
        }],
        ..SystemLook::default()
    };
    let accented = resolved(Some(&follows), None, None, Mode::HighContrast, &accented);
    assert_eq!(token(&accented, "color.accent"), "#0050a0");
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn a_theme_that_follows_the_system_takes_its_first_readable_accent() {
    let follows = Files::default_theme()
        .edit("qordia-theme.json", |m| m["accent"] = json!("system"))
        .load()
        .unwrap();
    let pale = Srgb8 {
        red: 0xcc,
        green: 0xdd,
        blue: 0xff,
    };
    let deep = Srgb8 {
        red: 0x00,
        green: 0x50,
        blue: 0xa0,
    };
    let look = SystemLook {
        accent: vec![pale, deep],
        ..SystemLook::default()
    };
    let light = resolved(Some(&follows), None, None, Mode::Light, &look);
    assert_eq!(
        (
            token(&light, "color.accent"),
            token(&light, "color.textOnAccent")
        ),
        ("#0050a0".to_owned(), "#ffffff".to_owned())
    );
    // Aliases of the accent follow it, and the manifest's own accent wins over it.
    assert_eq!(token(&light, "color.focus"), "#0050a0");
    let desk =
        tree(&json!({ "color": { "accent": { "$type": "color", "$value": rgb(0x80, 0, 0) } } }));
    let chosen = resolved(Some(&follows), Some(&desk), None, Mode::Light, &look);
    assert_eq!(token(&chosen, "color.accent"), "#800000");
    assert_eq!(token(&chosen, "color.textOnAccent"), "#ffffff");
    let dark = resolved(Some(&follows), None, None, Mode::Dark, &look);
    assert_eq!(
        (
            token(&dark, "color.accent"),
            token(&dark, "color.textOnAccent")
        ),
        ("#ccddff".to_owned(), "#000000".to_owned())
    );
    let unreadable = SystemLook {
        accent: vec![pale],
        ..SystemLook::default()
    };
    assert_eq!(
        token(
            &resolved(Some(&follows), None, None, Mode::Light, &unreadable),
            "color.accent"
        ),
        "#0a5bd3"
    );
    // A theme that keeps its own accent ignores the system's.
    assert_eq!(
        token(
            &resolved(None, None, None, Mode::Light, &look),
            "color.accent"
        ),
        "#0a5bd3"
    );
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn a_theme_without_high_contrast_gives_its_light_or_dark_tokens_there() {
    let brand = Files::default_theme()
        .edit("tokens/dark.tokens.json", |t| {
            t["only"] = json!({ "$type": "number", "$value": 1 });
        })
        .load()
        .unwrap();
    let dark = SystemLook {
        dark: true,
        high_contrast: true,
        ..SystemLook::default()
    };
    assert_eq!(
        token(
            &resolved(Some(&brand), None, None, Mode::HighContrast, &dark),
            "only"
        ),
        "1"
    );
    let light = SystemLook {
        high_contrast: true,
        ..SystemLook::default()
    };
    assert_eq!(
        token(
            &resolved(Some(&brand), None, None, Mode::HighContrast, &light),
            "only"
        ),
        ""
    );
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn layers_that_break_the_contract_or_clash_are_refused() {
    let wrong = tree(&json!({ "color": { "surface": { "$type": "number", "$value": 1 } } }));
    let clash = tree(&json!({ "color": { "text-muted": { "$type": "number", "$value": 1 } } }));
    let looped =
        tree(&json!({ "a": { "$type": "number", "$value": "{b}" }, "b": { "$value": "{a}" } }));
    let look = SystemLook::default();
    let problems = |desk: &TokenTree| {
        let refused = over_default(None, Some(desk), None, Mode::Light, &look).unwrap_err();
        lines(refused.issues())
    };
    has(
        &problems(&wrong),
        "theme#color.surface: `color.surface` is a `number`, not a `color`",
    );
    has(&problems(&clash), "the same CSS name, --q-color-text-muted");
    has(&problems(&looped), "leads back to it");
}

#[test]
fn pages_get_values_by_path_by_custom_property_and_as_declarations() {
    let resolved = resolved(None, None, None, Mode::Light, &SystemLook::default());
    assert_eq!(
        token(&resolved, "font.family.body"),
        r#""Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif"#
    );
    assert!(
        resolved
            .declarations()
            .contains("--q-color-text-muted: #5a6470;\n")
    );
    let variables = resolved.variables();
    assert_eq!(variables["--q-color-text-muted"], "#5a6470");
    assert_eq!(variables.len(), resolved.tokens().len());
    assert_eq!(
        resolved.srgb("color.accent"),
        Some(Srgb8 {
            red: 0x0a,
            green: 0x5b,
            blue: 0xd3
        })
    );
    assert_eq!(resolved.srgb("space.md"), None);
}

#[test]
fn native_chrome_gets_a_translucent_colour_as_it_shows_over_the_surface() {
    let mut black = rgb(0, 0, 0);
    black["alpha"] = json!(0.25);
    let desk = tree(&json!({ "chrome": { "titleBar": { "background": {
        "$type": "color", "$value": black
    } } } }));
    let resolved = resolved(None, Some(&desk), None, Mode::Light, &SystemLook::default());
    // A quarter black over the default light theme's white surface.
    let gray = Some(Srgb8 {
        red: 0xbf,
        green: 0xbf,
        blue: 0xbf,
    });
    assert_eq!(resolved.srgb("chrome.titleBar.background"), gray);
}

#[test]
fn css_variables_follow_the_path() {
    assert_eq!(css_variable("color.textMuted"), "--q-color-text-muted");
    assert_eq!(
        css_variable("chrome.titleBar.background"),
        "--q-chrome-title-bar-background"
    );
    assert_eq!(css_variable("brand.accent.$root"), "--q-brand-accent");
    assert_eq!(css_variable("acid green.é"), "--q-acid\\ green-é");
    assert_eq!(css_variable("a_b-c9"), "--q-a_b-c9");
    assert_eq!(css_variable("a</b\u{7}"), "--q-a\\<\\/b\\7 ");
    assert_eq!(css_property("acid green.é"), "--q-acid green-é");
    assert_eq!(css_property("color.textMuted"), "--q-color-text-muted");
}

#[test]
#[cfg_attr(
    miri,
    ignore = "thousands of tokens, slow under Miri; the test step runs it"
)]
fn the_layers_hold_at_most_theme_tokens_tokens_merged() {
    let max = qordia_core::Limit::ThemeTokens.max();
    let tokens = (0..max).map(|n| (format!("t{n}"), json!({ "$type": "number", "$value": n })));
    let desk = tree(&serde_json::Value::Object(tokens.collect()));
    let refused = over_default(None, Some(&desk), None, Mode::Light, &SystemLook::default());
    let problems = lines(refused.unwrap_err().issues());
    has(&problems, "theme: theme_tokens");
    assert_eq!(problems.len(), 1, "{problems:#?}");
}
