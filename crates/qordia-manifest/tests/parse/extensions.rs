//! The extensions a desk lists.

use qordia_manifest::{ModuleSource, Permission, parse};
use url::Url;

use crate::support::{issues, local, manifest};

#[test]
fn extensions_come_from_packages_and_folders_on_this_computer() {
    let top = r#", "extensions": [
        {"source": "@acme/pricer", "permissions": ["state.shared"]},
        {"source": "./extensions/news"}
    ]"#;
    let parsed = parse(manifest("", "", top).as_bytes(), &local()).unwrap();
    let extensions = parsed.extensions();
    assert_eq!(
        extensions[0].source,
        ModuleSource::Package("@acme/pricer".to_owned())
    );
    let state = [Permission::StateShared].into_iter().collect();
    assert_eq!(extensions[0].permissions, Some(state));
    let news = Url::parse("file:///C:/desk/extensions/news/").unwrap();
    assert_eq!(extensions[1].source, ModuleSource::Folder(news));
    let none = parse(manifest("", "", "").as_bytes(), &local()).unwrap();
    assert_eq!(none.extensions(), &[]);
}

#[test]
fn an_extension_comes_from_no_url_or_tgz_and_is_listed_once() {
    let top = r#", "modules": [{"source": "@acme/pricer"}], "extensions": [
        {"source": "https://acme.example/pricer/"},
        {"source": "./pricer.tgz", "integrity": "sha512-AAAA"},
        {"source": "@acme/pricer"},
        {"source": "@acme/news"},
        {"source": "@acme/news"}
    ]"#;
    let found: Vec<String> = issues(&manifest("", "", top))
        .iter()
        .map(|i| format!("{}: {}", i.path, i.problem))
        .collect();
    let elsewhere = "an extension comes from a package or folder beside the manifest, never from a URL or a .tgz";
    assert_eq!(
        found,
        [
            format!("extensions[0].source: {elsewhere}"),
            format!("extensions[1].source: {elsewhere}"),
            "extensions[2].source: `@acme/pricer` is already listed".to_owned(),
            "extensions[4].source: `@acme/news` is already listed".to_owned(),
        ]
    );
}

#[test]
fn a_desk_from_a_url_has_no_extensions() {
    let top = r#", "extensions": [{"source": "@acme/pricer"}]"#;
    let remote = Url::parse("https://desks.acme.example/trading/qordia.json").unwrap();
    let error = parse(manifest("", "", top).as_bytes(), &remote).unwrap_err();
    let found: Vec<&str> = error.issues().iter().map(|i| i.path.as_str()).collect();
    assert_eq!(found, ["extensions"]);
}
