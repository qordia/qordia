//! The desk's theme.

use qordia_manifest::{DeskTheme, ModeChoice, ModuleSource, parse};
use url::Url;

use crate::support::{issues, local, manifest};

#[test]
fn a_desk_without_a_theme_has_the_default_following_the_system() {
    let parsed = parse(manifest("", "", "").as_bytes(), &local()).unwrap();
    assert_eq!(parsed.theme(), &DeskTheme::default());
    assert_eq!(parsed.theme().mode, ModeChoice::System);
}

#[test]
fn a_theme_comes_from_a_package_a_folder_or_a_pinned_tgz() {
    let theme = |json: &str| {
        let top = format!(r#", "theme": {json}"#);
        parse(manifest("", "", &top).as_bytes(), &local())
            .unwrap()
            .theme()
            .clone()
    };
    let accent =
        r#"{"color": {"accent": {"$value": {"colorSpace": "srgb", "components": [0, 0, 1]}}}}"#;
    let package = theme(&format!(
        r#"{{"source": "@acme/qordia-theme", "mode": "dark", "overrides": {accent}}}"#
    ));
    let name = "@acme/qordia-theme".to_owned();
    assert_eq!(package.source, Some(ModuleSource::Package(name)));
    assert_eq!(package.mode, ModeChoice::Dark);
    let accent = &package.overrides["color"]["accent"]["$value"];
    assert_eq!(accent["colorSpace"], "srgb");
    let folder = theme(r#"{"source": "./themes/acme"}"#);
    let url = Url::parse("file:///C:/desk/themes/acme/").unwrap();
    assert_eq!(folder.source, Some(ModuleSource::Folder(url)));
    let integrity = format!("sha512-{}", "A".repeat(86) + "==");
    let pinned = theme(&format!(
        r#"{{"source": "https://cdn.acme.example/acme-1.2.0.tgz", "integrity": "{integrity}"}}"#
    ));
    assert!(matches!(pinned.source, Some(ModuleSource::Pinned { .. })));
}

#[test]
fn a_theme_from_a_folder_url_or_pinning_nothing_is_refused() {
    let found = issues(&manifest(
        "",
        "",
        r#", "theme": {"source": "https://cdn.acme.example/acme/"}"#,
    ));
    assert_eq!(found[0].path, "theme.source");
    assert!(
        found[0].problem.contains("is the URL of a folder"),
        "{}",
        found[0]
    );
    let found = issues(&manifest("", "", r#", "theme": {"integrity": "sha512-x"}"#));
    assert_eq!(found[0].path, "theme.integrity");
    assert_eq!(found[0].problem, "it pins no theme");
    let found = issues(&manifest("", "", r#", "theme": {"source": "./acme.tgz"}"#));
    assert_eq!(found[0].path, "theme.source");
    let found = issues(&manifest(
        "",
        "",
        r#", "theme": {"source": "./acme.tgz", "integrity": "sha256-x"}"#,
    ));
    assert_eq!(found[0].path, "theme.integrity");
}
