use qordia_theme::default_files;
use serde_json::Value;

use super::*;

/// A theme of the default theme's files.
fn default() -> Theme {
    Theme {
        files: default_files(),
    }
}

fn parse(json: &str) -> Value {
    serde_json::from_str(json).unwrap()
}

#[test]
fn the_default_theme_checks_clean() {
    assert_eq!(default().validate(), r#"{"errors":[],"warnings":[]}"#);
}

#[test]
fn code_and_paths_no_theme_may_hold_are_errors() {
    let mut theme = default();
    theme.add("tokens/x.js", b"alert(1)");
    theme.add("con.json", b"{}");
    let report = parse(&theme.validate());
    let paths: Vec<&str> = report["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, ["con.json", "tokens/x.js"]);
    let problem = report["errors"][1]["problem"].as_str().unwrap();
    assert!(problem.contains("holds only JSON"), "{problem}");
}

#[test]
fn a_mode_gives_each_token_and_its_declaration() {
    let dark = parse(&default().resolve("dark", false, false).unwrap());
    assert_eq!(dark["tokens"]["color.surface"], "#1b1d21");
    let declarations = dark["declarations"].as_str().unwrap();
    assert!(declarations.contains("--q-color-surface: #1b1d21;\n"));

    let contrast = parse(&default().resolve("high-contrast", true, true).unwrap());
    assert_eq!(contrast["tokens"]["color.surface"], "Canvas");
    assert_eq!(contrast["tokens"]["motion.duration.fast"], "0ms");
}

#[test]
fn a_wrong_mode_or_a_theme_that_does_not_load_is_refused() {
    let wrong = parse(&default().resolve("dim", false, false).unwrap_err());
    assert_eq!(wrong[0]["problem"], "`dim` is not a mode");
    assert_eq!(wrong[0]["fix"], "give one of light, dark, high-contrast");
    let mut refused = default();
    refused.add("a*b.json", b"{}");
    let refused = refused.resolve("light", false, false).unwrap_err();
    assert_eq!(parse(&refused)[0]["path"], "a*b.json");
    let empty = Theme::new().resolve("light", false, false).unwrap_err();
    assert!(empty.contains("qordia-theme.json"), "{empty}");
}
