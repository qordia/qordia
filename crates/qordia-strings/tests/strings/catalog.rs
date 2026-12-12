use qordia_manifest::Issues;
use qordia_strings::{Entries, Message, Plural, catalog};

fn read(json: &str) -> (Entries, Vec<String>) {
    let mut issues = Issues::default();
    let entries = catalog(json.as_bytes(), "strings/fr.json", &mut issues);
    let problems = issues.finish(Some(())).err().map(|error| {
        let issues = error.issues().iter();
        issues
            .map(|issue| format!("{}: {}", issue.path, issue.problem))
            .collect()
    });
    (entries, problems.unwrap_or_default())
}

#[test]
fn a_catalog_keeps_strings_and_plurals_by_key() {
    let (entries, problems) = read(
        r#"{
            "$schema": "https://qordia.dev/schemas/catalog.v1.json",
            "qordia.dock.pin": "Épingler",
            "acme.toasts.count": { "one": "{count} toast", "other": "{count} toasts" }
        }"#,
    );
    assert!(problems.is_empty(), "{problems:?}");
    let count = Plural {
        one: Some("{count} toast".to_owned()),
        other: "{count} toasts".to_owned(),
        few: None,
        many: None,
        two: None,
        zero: None,
    };
    let expected = Entries::from([
        ("acme.toasts.count".to_owned(), Message::Plural(count)),
        (
            "qordia.dock.pin".to_owned(),
            Message::String("Épingler".to_owned()),
        ),
    ]);
    assert_eq!(entries, expected);
}

#[test]
fn a_key_that_names_no_modules_string_is_left_out_where_it_is() {
    let (entries, problems) = read(
        r#"{ "pin": "a", "qordia.dock.2pin": "b", "qordia.dock.pin-x": "c", "Qordia.dock.pin": "d",
             "qordia.dock.pin": "e" }"#,
    );
    assert_eq!(entries.keys().collect::<Vec<_>>(), ["qordia.dock.pin"]);
    assert_eq!(problems.len(), 4, "{problems:?}");
    assert!(
        problems[0].starts_with(r#"strings/fr.json["Qordia.dock.pin"]: "#),
        "{problems:?}"
    );
}

#[test]
fn a_catalog_that_is_not_one_is_refused_where_it_is() {
    for json in [
        r#"{ "qordia.dock.count": { "one": "a" } }"#,
        "[",
        r#"{ "a.b": 1 }"#,
    ] {
        let (entries, problems) = read(json);
        assert!(entries.is_empty());
        assert!(problems[0].starts_with("strings/fr.json "), "{problems:?}");
    }
}

#[test]
fn a_key_is_a_modules_id_and_a_name() {
    let json = r#"{ "qordia.dock.pin": "a", "acme-x.toasts.closeAll2": "b", "pin": "c",
        ".pin": "d", "qordia.dock.": "e", "qordia..pin": "f", "qordia.dock.p_n": "g" }"#;
    let (entries, problems) = read(json);
    let kept: Vec<&str> = entries.keys().map(String::as_str).collect();
    assert_eq!(kept, ["acme-x.toasts.closeAll2", "qordia.dock.pin"]);
    assert_eq!(problems.len(), 5, "{problems:?}");
}
