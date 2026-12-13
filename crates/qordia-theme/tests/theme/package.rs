//! What a theme or string package may hold: data, never code, and nothing npm runs or installs.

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
    for file in ["npm-shrinkwrap.json", "assets/Node_Modules/x/package.json"] {
        let problems = Files::default_theme().set(file, "{}").problems();
        let problem = "a theme or string package brings no other package";
        has(&problems, &format!("{file}: {problem}"));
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
        "scripts": { "postinstall": "x", "test": "x", "prepack": "x" },
        "peerDependencies": { "x": "1" }, "bundleDependencies": true, "_hasShrinkwrap": true }"#;
    let problems = Files::default_theme()
        .set("package.json", package)
        .problems();
    for problem in [
        "#bin: a theme or string package gives no commands",
        "#scripts.postinstall: a theme or string package runs nothing",
        "#scripts.prepack: a theme or string package runs nothing",
        "#directories.bin: a theme or string package gives no commands",
        "#peerDependencies: a theme or string package brings no other package",
        "#bundleDependencies: a theme or string package brings no other package",
        "#_hasShrinkwrap: a theme or string package brings no other package",
    ] {
        has(&problems, &format!("package.json{problem}"));
    }
    assert_eq!(problems.len(), 7, "{problems:#?}");
    has(
        &Files::default_theme().set("package.json", "{").problems(),
        "package.json: it is not JSON",
    );
    let plain = r#"{ "name": "t", "scripts": { "test": "x" }, "dependencies": {} }"#;
    assert!(
        Files::default_theme()
            .set("package.json", plain)
            .load()
            .is_ok()
    );
}
