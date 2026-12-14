//! A desk's theme as it runs: its layers, owned, which resolve in every mode.

use qordia_core::Limit;
use qordia_theme::{
    Layers, MemoryTheme, Mode, SourceError, SystemLook, ThemeFile, ThemeFiles, ThemeStack,
};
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
    assert_eq!(stack.package().about().id(), "acme.brand");
    assert_eq!(
        ThemeStack::plain(DEFAULT.clone()).package().about().id(),
        DEFAULT.about().id()
    );
    assert!(matches!(stack.layers(), Layers { desk: None, .. }));

    let broken = tree(&json!({ "color": { "accent": { "$value": "{color.nope}" } } }));
    let error = ThemeStack::new(DEFAULT.clone(), None, Some(broken)).unwrap_err();
    has(&lines(error.issues()), "`{color.nope}` names nothing");
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn the_teams_tokens_go_over_the_desks_once_they_resolve() {
    let accent = |red: f64| {
        let value = json!({ "colorSpace": "srgb", "components": [red, 0, 0] });
        tree(&json!({ "color": { "accent": { "$type": "color", "$value": value } } }))
    };
    let desk = ThemeStack::new(DEFAULT.clone(), None, Some(accent(0.5))).unwrap();
    let team = desk.clone().with_team(&accent(0.8)).unwrap();
    let team = team.with_team(&accent(1.0)).unwrap();
    let shown = |stack: &ThemeStack| {
        let resolved = stack.resolve(Mode::Light, &SystemLook::default()).unwrap();
        resolved.tokens()["color.accent"].clone()
    };
    assert_eq!(
        (shown(&desk), shown(&team)),
        ("#800000".to_owned(), "#ff0000".to_owned())
    );
    let broken = tree(&json!({ "color": { "accent": { "$value": "{color.nope}" } } }));
    let error = desk.with_team(&broken).unwrap_err();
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

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn a_stack_gives_its_themes_fonts_under_families_of_their_own() {
    let fonts = json!([
        { "family": "Acme Sans", "src": "assets/acme.woff2", "weight": "400 700" },
        { "family": "Acme Sans", "src": "assets/acme-italic.woff2", "style": "italic" }
    ]);
    let brand = Files::default_theme()
        .set("assets/acme.woff2", "x")
        .set("assets/acme-italic.woff2", "x")
        .edit("qordia-theme.json", |m| {
            m["id"] = json!("acme.brand");
            m["assets"] = json!({ "fonts": fonts });
        })
        .load()
        .unwrap();
    let px = |value: f64| json!({ "value": value, "unit": "px" });
    let desk = tree(&json!({
        "font": { "family": { "body": { "$type": "fontFamily",
            "$value": ["Acme Sans", "Segoe UI", "sans-serif"] } } },
        "type": { "body": { "$type": "typography", "$value": {
            "fontFamily": "acme sans", "fontSize": px(14.0), "fontWeight": 400,
            "letterSpacing": px(0.0), "lineHeight": 1.4 } } }
    }));
    let stack = ThemeStack::new(DEFAULT.clone(), Some(brand), Some(desk)).unwrap();
    let shown = |stack: &ThemeStack| {
        let resolved = stack.resolve(Mode::Light, &SystemLook::default()).unwrap();
        let variables = resolved.variables();
        let shown = |name: &str| variables.get(name).cloned().unwrap();
        (shown("--q-font-family-body"), shown("--q-type-body"))
    };
    assert!(stack.faces().is_empty(), "no files to read them from");
    assert_eq!(shown(&stack).0, r#""Acme Sans", "Segoe UI", sans-serif"#);

    let stack = stack.with_files(Some(ThemeFiles::new(MemoryTheme::default())));
    let faces = stack.faces();
    let families: Vec<&str> = faces.iter().map(|face| face.family.as_str()).collect();
    assert_eq!(families, ["Acme Sans (acme.brand)"; 2]);
    let italic = faces.get(1).unwrap().font;
    assert_eq!(
        (italic.file.as_str(), italic.italic),
        ("assets/acme-italic.woff2", true)
    );
    let (body, typography) = shown(&stack);
    let after = r#""Acme Sans (acme.brand)", "Acme Sans", "Segoe UI", sans-serif"#;
    assert_eq!(body, after, "the family stands behind its face");
    let either_case = r#"400 14px/1.4 "Acme Sans (acme.brand)", "acme sans""#;
    assert_eq!(typography, either_case);
}
