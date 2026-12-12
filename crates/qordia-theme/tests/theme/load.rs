//! Loading a theme package: what it may hold, its manifest, its assets and the limits.

use qordia_core::Limit;
use qordia_theme::{Assets, Backdrop, Mode, SystemLook, ThemeFile};
use serde_json::json;

use crate::support::{Files, has};

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn a_theme_that_holds_code_or_a_path_no_theme_may_hold_is_refused() {
    let problems = Files::default_theme().set("con.json", "{}").problems();
    has(
        &problems,
        "con.json: `con.json` is not a path inside the package",
    );
    for code in [
        "index.js",
        "assets/run.mjs",
        "style.css",
        "page.html",
        "bin/tool.exe",
        ".npmrc",
    ] {
        let problems = Files::default_theme().set(code, "x").problems();
        has(
            &problems,
            &format!("{code}: a theme or string package holds only JSON"),
        );
    }
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn a_theme_may_hold_data_and_notes() {
    let files = [
        "assets/a.png",
        "assets/b.WOFF2",
        "assets/c.wav",
        "README.md",
        "LICENSE",
        "notes.txt",
    ];
    let theme = files
        .iter()
        .fold(Files::default_theme(), |theme, file| theme.set(file, "x"));
    assert!(theme.load().is_ok());
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn a_package_json_that_runs_something_is_refused() {
    let package = r#"{ "name": "t", "bin": "x", "directories": { "bin": "d" },
        "scripts": { "postinstall": "x", "test": "x", "prepack": "x" } }"#;
    let problems = Files::default_theme()
        .set("package.json", package)
        .problems();
    for problem in [
        "#bin: a theme or string package gives no commands",
        "#scripts.postinstall: a theme or string package runs nothing",
        "#scripts.prepack: a theme or string package runs nothing",
        "#directories.bin: a theme or string package gives no commands",
    ] {
        has(&problems, &format!("package.json{problem}"));
    }
    assert_eq!(problems.len(), 4, "{problems:#?}");
    has(
        &Files::default_theme().set("package.json", "{").problems(),
        "package.json: it is not JSON",
    );
    let plain = r#"{ "name": "t", "scripts": { "test": "x" } }"#;
    assert!(
        Files::default_theme()
            .set("package.json", plain)
            .load()
            .is_ok()
    );
}

#[test]
fn json_files_may_start_with_a_byte_order_mark() {
    let mut files = Files::default_theme();
    for path in [
        "default.resolver.json",
        "tokens/light.tokens.json",
        "package.json",
    ] {
        let bytes = files.bytes(path).unwrap_or_else(|| b"{}".to_vec());
        files = files.set(path, [&b"\xEF\xBB\xBF"[..], &bytes].concat());
    }
    assert!(files.load().is_ok(), "{:?}", files.load().err());
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn the_manifest_is_checked_field_by_field() {
    let problems = Files::default_theme()
        .edit("qordia-theme.json", |m| {
            m["id"] = json!("Acme Brand");
            m["version"] = json!("one");
            m["engine"] = json!("soon");
            m["name"] = json!(" ");
            m["productName"] = json!("");
        })
        .problems();
    has(&problems, "id: `Acme Brand` is not a theme id");
    has(&problems, "version: `one` is not a version");
    has(&problems, "engine: `soon` is not a range of versions");
    has(&problems, "name: it is empty");
    has(&problems, "productName: it is empty");
    let unknown = Files::default_theme().edit("qordia-theme.json", |m| m["colour"] = json!(1));
    has(&unknown.problems(), "colour");
    has(
        &Files::default_theme()
            .set("qordia-theme.json", "[")
            .problems(),
        "EOF while parsing",
    );
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn what_the_manifest_says_is_kept() {
    let theme = Files::default_theme()
        .edit("qordia-theme.json", |m| {
            m["productName"] = json!("Acme Desk");
            m["accent"] = json!("system");
            m["chrome"] = json!({ "backdrop": "mica" });
        })
        .load()
        .unwrap();
    let about = theme.about();
    assert_eq!(about.version().to_string(), "1.0.0");
    assert!(about.engine().matches(&semver::Version::new(0, 5, 0)));
    assert_eq!(theme.product(), "Acme Desk");
    assert!(theme.system_accent());
    assert_eq!(theme.backdrop(), Backdrop::Mica);
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn assets_are_files_of_the_theme_of_the_right_type_and_size() {
    let big = vec![0_u8; Limit::ThemeAssetBytes.max() + 1];
    let assets = json!({
        "logo": "./assets/logo.svg", "appIcon": "assets/logo.svg", "trayIcon": "assets/missing.png",
        "splash": "assets/big.png", "logoDark": "../logo.svg",
        "sounds": { "notification": "assets/ping.wav" },
        "fonts": [
            { "family": "Acme", "src": "assets/acme.woff2", "weight": "400 700", "style": "italic" },
            { "family": " ", "src": "assets/acme.woff2", "weight": "700 400" }
        ]
    });
    let files = Files::default_theme()
        .set("assets/logo.svg", "<svg/>")
        .set("assets/big.png", big)
        .set("assets/ping.wav", "x")
        .set("assets/acme.woff2", "x");
    let problems = files
        .clone()
        .edit("qordia-theme.json", |m| m["assets"] = assets.clone())
        .problems();
    has(
        &problems,
        "assets.appIcon: `assets/logo.svg` is not of a type this takes",
    );
    has(
        &problems,
        "assets.trayIcon: the theme has no file `assets/missing.png`",
    );
    has(&problems, "assets.splash: theme_asset_bytes");
    has(
        &problems,
        "assets.logoDark: `../logo.svg` is not a path inside the package",
    );
    has(&problems, "assets.fonts[1].family: it is empty");
    has(
        &problems,
        "assets.fonts[1].weight: `700 400` is not a weight",
    );
    let good = json!({
        "logo": "assets/logo.svg", "sounds": { "notification": "assets/ping.wav" },
        "fonts": [{ "family": "Acme", "src": "assets/acme.woff2", "weight": "400 700", "style": "italic" }]
    });
    let theme = files
        .edit("qordia-theme.json", |m| m["assets"] = good)
        .load()
        .unwrap();
    let assets = theme.assets();
    assert_eq!(
        assets.logo,
        Some(ThemeFile::parse("assets/logo.svg").unwrap())
    );
    assert_eq!(
        assets.notification_sound,
        Some(ThemeFile::parse("assets/ping.wav").unwrap())
    );
    let font = assets.fonts.first().unwrap();
    assert_eq!(
        (font.family.as_str(), font.weight.as_str(), font.italic),
        ("Acme", "400 700", true)
    );
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn the_desk_serves_a_themes_assets_and_no_other_file() {
    let assets = json!({
        "logo": "assets/logo.svg", "sounds": { "notification": "assets/ping.wav" },
        "fonts": [{ "family": "Acme", "src": "assets/acme.woff2" }]
    });
    let theme = Files::default_theme()
        .set("assets/logo.svg", "<svg/>")
        .set("assets/ping.wav", "x")
        .set("assets/acme.woff2", "x")
        .set("assets/notes.txt", "x")
        .edit("qordia-theme.json", |m| m["assets"] = assets)
        .load()
        .unwrap();
    let assets = theme.assets();
    for asset in ["assets/logo.svg", "assets/ping.wav", "assets/acme.woff2"] {
        assert_eq!(assets.file(asset).map(ThemeFile::as_str), Some(asset));
    }
    for other in ["assets/notes.txt", "qordia-theme.json", "/assets/logo.svg"] {
        assert!(assets.file(other).is_none(), "{other} is no asset");
    }
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn a_theme_gives_at_most_theme_fonts_fonts() {
    let font = json!({ "family": "Acme", "src": "acme.woff2" });
    let fonts = |count: usize| json!({ "fonts": vec![font.clone(); count] });
    let files = Files::default_theme().set("acme.woff2", "x");
    let max = Limit::ThemeFonts.max();
    let theme = files
        .clone()
        .edit("qordia-theme.json", |m| m["assets"] = fonts(max))
        .load()
        .unwrap();
    assert_eq!(theme.assets().fonts.len(), max);
    let problems = files
        .edit("qordia-theme.json", |m| m["assets"] = fonts(max + 1))
        .problems();
    has(&problems, "assets.fonts: theme_fonts");
}

#[test]
#[cfg_attr(miri, ignore = "a 4 MiB file, slow under Miri; the test step runs it")]
fn a_theme_reads_at_most_theme_files_files_of_theme_bytes() {
    let max = Limit::ThemeFiles.max();
    // The manifest and the resolver are two of them.
    let sources = |count: usize| {
        (0..count)
            .map(|n| json!({ "$ref": format!("tokens/t{n}.json") }))
            .collect::<Vec<_>>()
    };
    let mut files = Files::default_theme();
    for n in 0..max {
        files = files.set(&format!("tokens/t{n}.json"), "{}");
    }
    let within = files.clone().edit("default.resolver.json", |r| {
        r["sets"]["base"]["sources"] = json!(sources(max - 4));
    });
    assert!(within.load().is_ok(), "{:?}", within.load().err());
    let over = files.edit("default.resolver.json", |r| {
        r["sets"]["base"]["sources"] = json!(sources(max - 3));
    });
    has(&over.problems(), "theme_files");
    let big = format!("{{\"x\": \"{}\"}}", "a".repeat(Limit::ThemeBytes.max()));
    has(
        &Files::default_theme()
            .set("tokens/base.tokens.json", big)
            .problems(),
        "too large",
    );
}

#[test]
#[cfg_attr(
    miri,
    ignore = "thousands of files, slow under Miri; the test step runs it"
)]
fn a_theme_lists_at_most_module_files_files() {
    let files = (0..=Limit::ModuleFiles.max()).fold(Files::default_theme(), |theme, n| {
        theme.set(&format!("n/{n}.txt"), "")
    });
    has(
        &files.problems(),
        "its files cannot be listed: it is too large",
    );
}

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn a_missing_or_broken_token_file_is_reported() {
    let missing = Files::default_theme().edit("qordia-theme.json", |m| {
        m["tokens"] = json!("nowhere.resolver.json");
    });
    has(
        &missing.problems(),
        "nowhere.resolver.json: it cannot be read: there is no such file",
    );
    has(
        &Files::default_theme()
            .edit("qordia-theme.json", |m| m["tokens"] = json!("/abs.json"))
            .problems(),
        "tokens:",
    );
    has(
        &Files::default_theme()
            .set("tokens/light.tokens.json", "{")
            .problems(),
        "tokens/light.tokens.json: it is not JSON",
    );
    let bad = Files::default_theme().edit("tokens/light.tokens.json", |t| {
        t["color"]["a.b"] = json!({ "$value": 1 });
    });
    has(
        &bad.problems(),
        "tokens/light.tokens.json#color.a.b: `a.b` is not a token name",
    );
}

#[test]
fn the_tray_takes_the_icon_for_its_taskbar_but_none_in_high_contrast() {
    let file = |path: &str| Some(ThemeFile::parse(path).unwrap());
    let look = |dark_taskbar, high_contrast| SystemLook {
        high_contrast,
        dark_taskbar,
        ..SystemLook::default()
    };
    let only_app = Assets {
        app_icon: file("app.png"),
        ..Assets::default()
    };
    let light = Assets {
        tray_icon: file("tray.png"),
        ..only_app.clone()
    };
    let both = Assets {
        tray_icon_dark: file("tray-dark.png"),
        ..light.clone()
    };
    assert_eq!(both.tray(&look(false, false)), file("tray.png").as_ref());
    assert_eq!(
        both.tray(&look(true, false)),
        file("tray-dark.png").as_ref()
    );
    assert_eq!(both.tray(&look(true, true)), None);
    assert_eq!(light.tray(&look(true, false)), file("tray.png").as_ref());
    assert_eq!(only_app.tray(&look(true, false)), file("app.png").as_ref());
    assert_eq!(Assets::default().tray(&look(false, false)), None);
}

#[test]
fn pages_take_the_logo_for_their_background() {
    let file = |path: &str| Some(ThemeFile::parse(path).unwrap());
    let light = Assets {
        logo: file("logo.svg"),
        ..Assets::default()
    };
    let dark = Assets {
        logo_dark: file("logo-dark.svg"),
        ..Assets::default()
    };
    let both = Assets {
        logo_dark: file("logo-dark.svg"),
        ..light.clone()
    };
    let system = |dark| SystemLook {
        dark,
        high_contrast: true,
        ..SystemLook::default()
    };
    let on = |assets: &Assets, mode, dark| assets.logo_on(mode, &system(dark)).cloned();
    assert_eq!(on(&both, Mode::Light, true), file("logo.svg"));
    assert_eq!(on(&both, Mode::Dark, false), file("logo-dark.svg"));
    assert_eq!(on(&both, Mode::HighContrast, true), file("logo-dark.svg"));
    assert_eq!(
        on(&both, Mode::HighContrast, false),
        file("logo.svg"),
        "a light high contrast"
    );
    assert_eq!(
        on(&dark, Mode::Light, false),
        file("logo-dark.svg"),
        "the only one"
    );
    assert_eq!(on(&light, Mode::Dark, false), file("logo.svg"));
    assert_eq!(on(&Assets::default(), Mode::Dark, false), None);
}
