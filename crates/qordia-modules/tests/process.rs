//! `parse` of extensions: modules whose program the runtime starts.
#![cfg(test)]

use std::collections::BTreeMap;

use qordia_modules::{Platform, Process, Program, parse};
use serde_json::{Value, json};
use url::Url;

fn location() -> Url {
    Url::parse("file:///C:/desk/node_modules/@acme/pricer/qordia-module.json").unwrap()
}

fn extension(process: &Value) -> Value {
    json!({ "id": "acme.pricer", "version": "1.0.0", "engine": "*", "title": "Pricer",
        "process": process })
}

fn issues(manifest: &Value) -> Vec<String> {
    let error = parse(manifest.to_string().as_bytes(), &location()).unwrap_err();
    let issues = error.issues().iter();
    issues
        .map(|i| format!("{}: {}", i.path, i.problem))
        .collect()
}

#[test]
fn an_extension_has_a_binary_for_each_platform_in_its_folder_or_a_package() {
    let process = json!({ "bin": {
        "win32-x64": "@acme/pricer-win32-x64/bin/pricer.exe",
        "linux-x64": "./bin/pricer",
    }});
    let module = parse(extension(&process).to_string().as_bytes(), &location()).unwrap();
    let own = "file:///C:/desk/node_modules/@acme/pricer/bin/pricer";
    let packaged = Program::Packaged {
        package: "@acme/pricer-win32-x64".to_owned(),
        path: "bin/pricer.exe".to_owned(),
    };
    let expected = BTreeMap::from([
        (Platform::LinuxX64, Program::Own(Url::parse(own).unwrap())),
        (Platform::Win32X64, packaged),
    ]);
    assert_eq!(module.process(), Some(&Process::Bin(expected)));
    assert_eq!(module.script(), None);
}

#[test]
fn an_extension_for_node_names_its_script() {
    let module = extension(&json!({ "node": "dist/main.js" }));
    let module = parse(module.to_string().as_bytes(), &location()).unwrap();
    let script = "file:///C:/desk/node_modules/@acme/pricer/dist/main.js";
    let expected = Process::Node(Url::parse(script).unwrap());
    assert_eq!(module.process(), Some(&expected));
}

#[test]
fn a_module_has_a_script_or_a_program_but_not_both() {
    let mut both = extension(&json!({ "node": "main.js" }));
    both["main"] = json!("index.js");
    let mut neither = extension(&json!({}));
    neither.as_object_mut().unwrap().remove("process");
    for manifest in [both, neither] {
        let found = issues(&manifest);
        assert_eq!(
            found,
            ["main: the module gives both `main` and `process`, or neither"]
        );
    }
    let found = issues(&extension(
        &json!({ "node": "main.js", "bin": { "win32-x64": "./a.exe" } }),
    ));
    assert_eq!(
        found,
        ["process: it gives both `bin` and `node`, or neither"]
    );
}

#[test]
fn an_extension_shows_no_window_contributes_nothing_and_has_no_permission_a_page_needs() {
    let mut manifest = extension(&json!({ "node": "main.js" }));
    manifest["window"] = json!({ "width": 400, "height": 300 });
    manifest["contributes"] = json!({ "commands": [] });
    manifest["permissions"] = json!(["state.shared", "notifications.manage"]);
    let found = issues(&manifest);
    assert_eq!(
        found,
        [
            "window: an extension has no window",
            "contributes: an extension adds nothing else to the desk",
            "permissions: an extension has no page, so it cannot use `notifications.manage`",
        ]
    );
}

#[test]
fn each_program_is_for_a_known_platform_and_stays_in_its_folder_or_package() {
    let found = issues(&extension(&json!({ "bin": { "win32-ia32": "./a.exe" } })));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].starts_with("process.bin") && found[0].contains("`win32-ia32`, expected one of"),
        "{found:?}"
    );
    for (name, raw) in [
        ("win32-x64", "../a.exe"),
        ("win32-x64", "@acme/pricer-win32-x64"),
        ("win32-x64", "@acme/pricer-win32-x64/../escape.exe"),
        ("win32-x64", "pricer/bin\\pricer.exe"),
        ("win32-x64", "Pricer/bin/pricer.exe"),
        ("win32-x64", "/bin/pricer.exe"),
        (
            "win32-x64",
            "@acme/pricer-win32-x64/C:/Windows/System32/cmd.exe",
        ),
        ("win32-x64", "@acme/pricer-win32-x64/bin/con.exe"),
    ] {
        let found = issues(&extension(&json!({ "bin": { name: raw } })));
        assert_eq!(found.len(), 1, "{name}: {raw}: {found:?}");
        assert!(
            found[0].starts_with(&format!("process.bin[\"{name}\"]: `")),
            "{found:?}"
        );
    }
}
