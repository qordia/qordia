use std::collections::BTreeMap;

use qordia_strings::{Entries, Field, Locale, Message, Plural, Strings};

fn locale(raw: &str) -> Locale {
    Locale::parse(raw).unwrap()
}

fn text(value: &str) -> Message {
    Message::String(value.to_owned())
}

fn entries(pairs: &[(&str, &str)]) -> Entries {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), text(value)))
        .collect()
}

#[test]
fn a_module_gets_its_own_strings_by_name_for_each_locale_of_its_chain() {
    let mut strings = Strings::default();
    let fr = [
        ("qordia.dock.pin", "Épingler"),
        ("qordia.dock-x.pin", "autre"),
        ("qordia.dockx.pin", "autre"),
        ("qordia.dock.part.pin", "autre"),
        ("qordia.dock.position#title", "Position"),
        ("qordia.dock.position=left", "Gauche"),
        ("qordia.launcher.show", "Afficher"),
    ];
    strings.add(locale("fr"), entries(&fr));
    strings.add(locale("de"), entries(&[("qordia.dock.pin", "Anheften")]));
    strings.add(locale("en"), entries(&[("qordia.dock.unpin", "Unpin")]));
    let given = strings.of_module("qordia.dock", &locale("fr-CA").chain());
    let expected = BTreeMap::from([
        ("en".to_owned(), entries(&[("unpin", "Unpin")])),
        ("fr".to_owned(), entries(&[("pin", "Épingler")])),
    ]);
    assert_eq!(given, expected);
    let locales: Vec<String> = strings.locales().map(ToString::to_string).collect();
    assert_eq!(locales, ["de", "en", "fr"]);
}

#[test]
fn a_string_given_later_replaces_the_one_before_and_the_rest_stay() {
    let mut strings = Strings::default();
    let plural = Plural {
        one: Some("1 fenêtre".to_owned()),
        other: "{count} fenêtres".to_owned(),
        few: None,
        many: None,
        two: None,
        zero: None,
    };
    let theme = Entries::from([
        ("a.b.c".to_owned(), text("theme")),
        ("a.b.d".to_owned(), Message::Plural(plural.clone())),
    ]);
    strings.add(locale("fr"), theme);
    strings.add(locale("fr"), entries(&[("a.b.c", "package")]));
    let expected = Entries::from([
        ("c".to_owned(), text("package")),
        ("d".to_owned(), Message::Plural(plural)),
    ]);
    let given = strings.of_module("a.b", &[locale("fr")]);
    assert_eq!(given, BTreeMap::from([("fr".to_owned(), expected)]));
}

#[test]
fn the_runtime_finds_a_text_in_the_first_locale_of_its_chain_that_has_it() {
    let mut strings = Strings::default();
    let fr = [
        ("qordia.dock.position#title", "Position"),
        ("qordia.dock.position=left", "Gauche"),
    ];
    strings.add(locale("fr"), entries(&fr));
    let plural = Plural {
        one: Some("une".to_owned()),
        other: "plusieurs".to_owned(),
        few: None,
        many: None,
        two: None,
        zero: None,
    };
    let counted = Entries::from([("qordia.desk.windows".to_owned(), Message::Plural(plural))]);
    strings.add(locale("fr-CA"), counted);
    let chain = locale("fr-CA").chain();
    let position = "qordia.dock.position";
    assert_eq!(
        strings.field(position, Field::Title, &chain),
        Some("Position")
    );
    assert_eq!(strings.field(position, Field::Description, &chain), None);
    assert_eq!(strings.label(position, "left", &chain), Some("Gauche"));
    assert_eq!(
        strings.string("qordia.desk", "windows", &chain),
        Some("plusieurs")
    );
    assert_eq!(
        strings.field(position, Field::Title, &locale("de").chain()),
        None
    );
}
