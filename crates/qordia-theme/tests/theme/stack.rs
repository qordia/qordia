//! A desk's theme as it runs: its layers, owned, which resolve in every mode.

use qordia_core::Limit;
use qordia_theme::{Layers, MemoryTheme, SourceError, ThemeFile, ThemeFiles, ThemeStack};
use serde_json::json;

use crate::support::{DEFAULT, Files, has, lines, tree};

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn a_stack_shows_its_package_and_refuses_tokens_that_do_not_resolve() {
    let brand = Files::default_theme()
        .edit("qordia-theme.json", |m| m["id"] = json!("acme.brand"))
        .load()
        .unwrap();
    let stack = ThemeStack::new(DEFAULT.clone(), Some(brand), None).unwrap();
    assert_eq!(stack.package().id(), "acme.brand");
    assert_eq!(
        ThemeStack::plain(DEFAULT.clone()).package().id(),
        DEFAULT.id()
    );
    assert!(matches!(stack.layers(), Layers { desk: None, .. }));

    let broken = tree(&json!({ "color": { "accent": { "$value": "{color.nope}" } } }));
    let error = ThemeStack::new(DEFAULT.clone(), None, Some(broken)).unwrap_err();
    has(&lines(error.issues()), "`{color.nope}` names nothing");
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn a_stack_reads_its_packages_assets_up_to_the_limit() {
    let mut files = MemoryTheme::default();
    files.insert("assets/tray.png", b"png".to_vec());
    files.insert("assets/huge.png", vec![0; Limit::ThemeAssetBytes.max() + 1]);
    let stack = ThemeStack::plain(DEFAULT.clone());
    assert!(stack.files().is_none());
    let stack = stack.with_files(Some(ThemeFiles::new(files)));
    let files = stack.files().unwrap();
    let asset = |path: &str| files.asset(&ThemeFile::parse(path).unwrap());
    assert_eq!(asset("assets/tray.png").unwrap(), b"png");
    assert!(matches!(
        asset("assets/huge.png"),
        Err(SourceError::TooLarge)
    ));
    assert_eq!(format!("{files:?}"), "ThemeFiles");
}
