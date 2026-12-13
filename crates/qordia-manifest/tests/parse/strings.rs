//! The desk's string packages.

use qordia_manifest::{ModuleSource, parse};

use crate::support::{issues, local, manifest};

#[test]
fn string_packages_come_in_their_order_from_packages_folders_or_pinned_tgzs() {
    let integrity = format!("sha512-{}", "A".repeat(86) + "==");
    let top = format!(
        r#", "strings": [{{"source": "@acme/qordia-strings-fr"}}, {{"source": "./strings/de"}},
            {{"source": "https://cdn.acme.example/es-1.0.0.tgz", "integrity": "{integrity}"}}]"#
    );
    let parsed = parse(manifest("", "", &top).as_bytes(), &local()).unwrap();
    let sources = parsed.strings();
    let name = "@acme/qordia-strings-fr".to_owned();
    assert_eq!(sources[0], ModuleSource::Package(name));
    assert!(
        matches!(&sources[1], ModuleSource::Folder(url) if url.path().ends_with("/strings/de/"))
    );
    assert!(matches!(sources[2], ModuleSource::Pinned { .. }));
    let none = parse(manifest("", "", "").as_bytes(), &local()).unwrap();
    assert_eq!(none.strings(), []);
}

#[test]
fn a_string_package_from_a_folder_url_or_past_the_limit_is_refused() {
    let found = issues(&manifest(
        "",
        "",
        r#", "strings": [{"source": "@acme/a"}, {"source": "https://cdn.acme.example/fr/"}]"#,
    ));
    assert_eq!(found[0].path, "strings[1].source");
    assert!(
        found[0].fix.contains("string package's .tgz"),
        "{}",
        found[0]
    );
    let many = vec![r#"{"source": "@acme/a"}"#; 21].join(", ");
    let found = issues(&manifest("", "", &format!(r#", "strings": [{many}]"#)));
    assert_eq!(found[0].path, "strings");
}
