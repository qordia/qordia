use qordia_strings::{Locale, MANIFEST_FILE, StringsError, StringsPackage, load};
use qordia_theme::MemoryTheme;

const MANIFEST: &str = r#"{ "id": "acme.strings-fr", "version": "1.2.0", "engine": "*",
    "name": "Acme French", "strings": "./strings/" }"#;

fn package(files: &[(&str, &str)]) -> Result<StringsPackage, StringsError> {
    let mut source = MemoryTheme::default();
    for (path, text) in files {
        source.insert(*path, text.as_bytes());
    }
    load(&source)
}

fn problems(files: &[(&str, &str)]) -> Vec<String> {
    let error = package(files).unwrap_err();
    error.issues().iter().map(ToString::to_string).collect()
}

#[test]
fn a_package_gives_its_strings_by_locale() {
    let loaded = package(&[
        (MANIFEST_FILE, MANIFEST),
        ("README.md", "French strings"),
        ("strings/README.md", "One file a locale"),
        ("strings/fr.json", r#"{ "qordia.dock.pin": "Épingler" }"#),
        ("strings/fr-CA.json", r#"{ "qordia.dock.pin": "Épingle" }"#),
    ])
    .unwrap();
    let about = loaded.about();
    assert_eq!(
        (about.id(), about.name(), about.version().to_string()),
        ("acme.strings-fr", "Acme French", "1.2.0".to_owned())
    );
    let locales: Vec<Locale> = loaded.into_catalogs().into_iter().map(|(l, _)| l).collect();
    let expected = ["fr-CA", "fr"].map(|raw| Locale::parse(raw).unwrap());
    assert_eq!(locales, expected);
}

#[test]
fn a_package_that_holds_code_or_runs_a_script_is_refused() {
    let problems = problems(&[
        (MANIFEST_FILE, MANIFEST),
        ("index.js", "alert(1)"),
        (
            "package.json",
            r#"{ "scripts": { "postinstall": "node x" } }"#,
        ),
    ]);
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(problems[0].contains("index.js"), "{problems:?}");
    assert!(problems[1].contains("postinstall"), "{problems:?}");
}

#[test]
fn a_package_is_refused_with_every_problem_of_its_manifest_and_files() {
    let manifest = r#"{ "id": "Acme", "version": "one", "engine": "*", "name": " ",
        "strings": "strings" }"#;
    let problems = problems(&[
        (MANIFEST_FILE, manifest),
        ("strings/french.json", "{}"),
        ("strings/de.json", r#"{ "pin": "x" }"#),
    ]);
    let wanted = [
        "id",
        "version",
        "name",
        "strings/de.json",
        "strings/french.json",
    ];
    assert_eq!(problems.len(), wanted.len(), "{problems:?}");
    for (problem, at) in problems.iter().zip(wanted) {
        assert!(problem.starts_with(&format!("at {at}")), "{problems:?}");
    }
    let error = package(&[(MANIFEST_FILE, manifest)]).unwrap_err();
    assert!(
        error
            .to_string()
            .starts_with("the string package has 3 problems"),
        "{error}"
    );
}

#[test]
fn a_package_needs_its_manifest_and_at_most_so_many_locales() {
    let missing = problems(&[("strings/fr.json", "{}")]);
    assert!(missing[0].contains("qordia-strings.json"), "{missing:?}");
    let mut files = vec![(MANIFEST_FILE.to_owned(), MANIFEST.to_owned())];
    files.extend((1..=121).map(|n| (format!("strings/en-{n:03}.json"), "{}".to_owned())));
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect();
    let many = problems(&files);
    assert!(many[0].contains("string_locales"), "{many:?}");
}
