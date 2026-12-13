use qordia_manifest::Integrity;
use qordia_modules::fakes::{packed, tgz};
use qordia_theme::{DEFAULT_FILES, ThemeFile, ThemeSource, default_files};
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
fn the_default_themes_files_start_a_theme() {
    let texts = parse(&default_texts());
    let mut theme = Theme::new();
    for (path, text) in texts.as_object().unwrap() {
        theme.add(path, text.as_str().unwrap().as_bytes());
    }
    assert_eq!(theme.files, default_files());
}

/// The report on the theme in the `.tgz` `bytes`, checked against their own integrity.
fn tarball_report(bytes: &[u8]) -> Value {
    parse(&validate_tarball(bytes, &Integrity::of(bytes).to_string()))
}

#[test]
fn a_theme_is_checked_in_its_tgz_as_npm_packs_it() {
    let package = br#"{ "name": "@acme/t", "version": "1.2.0" }"#;
    let mut files: Vec<(&str, &[u8])> = DEFAULT_FILES
        .iter()
        .map(|(path, text)| (*path, text.as_bytes()))
        .collect();
    let bare = packed(&files);
    assert_eq!(
        tarball_report(&bare),
        parse(r#"{"errors":[],"warnings":[]}"#)
    );
    files.push(("package.json", package));
    let named = tarball_report(&packed(&files));
    assert_eq!(
        (&named["name"], &named["version"]),
        (&"@acme/t".into(), &"1.2.0".into())
    );
    files.push(("x.js", b"alert(1)"));
    assert_eq!(tarball_report(&packed(&files))["errors"][0]["path"], "x.js");
    let loose = tarball_report(&tgz(&[(b"x.json", b"{}")]));
    assert_eq!(loose["errors"][0]["path"], ".");
}

#[test]
fn a_tgz_is_checked_only_when_it_is_the_one_pinned() {
    let bytes = packed(&[("qordia-theme.json", b"{}")]);
    for integrity in [Integrity::of(b"other").to_string(), "sha1-x".to_owned()] {
        let report = parse(&validate_tarball(&bytes, &integrity));
        let problem = report["errors"][0]["problem"].as_str().unwrap();
        assert!(
            problem.starts_with("it is not the .tgz the integrity "),
            "{problem}"
        );
        assert_eq!(report["errors"].as_array().unwrap().len(), 1);
    }
}

#[test]
fn a_package_json_is_checked_alone() {
    let listed = br#"{ "name": "t", "dependencies": { "x": "1" }, "dist": {} }"#;
    let report = parse(&check_package(listed));
    assert_eq!(report["errors"][0]["path"], "package.json#dependencies");
    assert_eq!(report["errors"].as_array().unwrap().len(), 1);
    assert_eq!(check_package(b"{}"), r#"{"errors":[],"warnings":[]}"#);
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
fn strings_the_runtime_would_refuse_the_theme_for_are_errors() {
    let mut theme = default();
    let file = ThemeFile::parse("qordia-theme.json").unwrap();
    let manifest = theme.files.read(&file, usize::MAX).unwrap();
    let mut manifest: Value = serde_json::from_slice(&manifest).unwrap();
    manifest["strings"] = "strings".into();
    theme.add("qordia-theme.json", manifest.to_string().as_bytes());
    theme.add(
        "strings/fr.json",
        r#"{"qordia.dock.pin": "Épingler"}"#.as_bytes(),
    );
    assert_eq!(theme.validate(), r#"{"errors":[],"warnings":[]}"#);
    theme.add("strings/fr.json", r#"{"pin": "Épingler"}"#.as_bytes());
    let report = parse(&theme.validate());
    assert_eq!(
        report["errors"][0]["path"], r#"strings/fr.json["pin"]"#,
        "{report}"
    );
}

#[test]
fn a_mode_gives_each_token_and_its_declaration() {
    let dark = parse(&default().resolve("dark", false, false).unwrap());
    assert_eq!(dark["tokens"]["color.surface"], "#1b1d21");
    assert_eq!(dark["variables"]["--q-color-surface"], "#1b1d21");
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
