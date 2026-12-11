//! What `qordia theme validate` and the runtime find in a theme.

use qordia_theme::{Report, check, default_files, validate};
use serde_json::json;

use crate::support::{Files, has, lines, rgb};

const LIGHT: &str = "tokens/light.tokens.json";

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn a_missing_contract_token_is_an_error() {
    let theme = Files::default_theme().edit(LIGHT, |t| {
        t["color"].as_object_mut().unwrap().remove("focus");
    });
    let report = check(&theme.load().unwrap());
    let errors = lines(&report.errors);
    has(
        &errors,
        "light mode: it has no `color.focus`, which Qordia's modules use",
    );
    assert_eq!(errors.len(), 1, "{errors:#?}");
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn a_contract_token_of_another_type_is_an_error() {
    let theme = Files::default_theme().edit(LIGHT, |t| {
        t["color"]["border"] =
            json!({ "$type": "dimension", "$value": { "value": 1, "unit": "px" } });
    });
    let errors = lines(&check(&theme.load().unwrap()).errors);
    has(
        &errors,
        "light mode#color.border: `color.border` is a `dimension`, not a `color`",
    );
}

#[test]
fn text_below_wcag_aa_is_a_warning() {
    let theme = Files::default_theme().edit(LIGHT, |t| {
        t["color"]["textMuted"] = json!({ "$value": rgb(0xaa, 0xaa, 0xaa) });
    });
    let report = check(&theme.load().unwrap());
    assert_eq!(report.errors, vec![]);
    let warnings = lines(&report.warnings);
    has(
        &warnings,
        "light mode: `color.textMuted` on `color.surface` has a contrast of 2.32:1, below the 4.5:1 of WCAG 2.2 AA",
    );
    has(&warnings, "`color.textMuted` on `color.surfaceRaised`");
    assert_eq!(warnings.len(), 2, "{warnings:#?}");
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn colours_with_alpha_are_laid_over_what_is_under_them() {
    // Black at 30% over white is #b3b3b3, too light for text.
    let theme = Files::default_theme().edit(LIGHT, |t| {
        t["color"]["text"] = json!({ "$value": { "colorSpace": "srgb", "components": [0, 0, 0], "alpha": 0.3 } });
    });
    has(
        &lines(&check(&theme.load().unwrap()).warnings),
        "`color.text` on `color.surface` has a contrast of 2.1",
    );
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn a_theme_s_high_contrast_mode_is_checked_too() {
    let theme = Files::default_theme()
        .set(
            "tokens/hc.tokens.json",
            r#"{ "color": { "$type": "color", "text": { "$value": "{color.surface}" } } }"#,
        )
        .edit("default.resolver.json", |r| {
            r["modifiers"]["mode"]["contexts"]["High-Contrast"] = json!([
                { "$ref": "tokens/light.tokens.json" },
                { "$ref": "tokens/hc.tokens.json" }
            ]);
        });
    let report = check(&theme.load().unwrap());
    has(
        &lines(&report.warnings),
        "high-contrast mode: `color.text` on `color.surface` has a contrast of 1.00:1",
    );
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn two_tokens_with_one_css_name_are_an_error() {
    let theme = Files::default_theme().edit(LIGHT, |t| {
        t["color"]["text-muted"] = json!({ "$value": rgb(0, 0, 0) });
    });
    let errors = lines(&check(&theme.load().unwrap()).errors);
    has(
        &errors,
        "`color.text-muted` and `color.textMuted` have the same CSS name, --q-color-text-muted",
    );
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn tokens_that_do_not_resolve_are_errors() {
    let theme = Files::default_theme().edit(LIGHT, |t| {
        t["color"]["focus"] = json!({ "$value": "{color.nowhere}" });
        t["color"]["danger"] = json!({ "$value": { "value": 1, "unit": "px" } });
    });
    let errors = lines(&check(&theme.load().unwrap()).errors);
    has(
        &errors,
        "light mode#color.focus: `{color.nowhere}` names nothing",
    );
    has(&errors, "light mode#color.danger: a colour has no `unit`");
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn validating_reports_what_loading_finds_or_else_what_checking_finds() {
    assert_eq!(validate(&default_files()), Report::default());
    let mut code = default_files();
    code.insert("x.js", "x");
    let report = validate(&code);
    has(
        &lines(&report.errors),
        "x.js: a theme or string package holds only JSON",
    );
    assert_eq!(report.warnings, []);
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn a_report_with_errors_refuses_and_one_without_gives_its_warnings() {
    let clean = check(&Files::default_theme().load().unwrap());
    assert_eq!(clean.clone().warnings_only().unwrap(), clean.warnings);
    let missing = Files::default_theme().edit(LIGHT, |t| t["color"] = json!({}));
    let error = check(&missing.load().unwrap()).warnings_only().unwrap_err();
    has(&lines(error.issues()), "light mode");
}
