use qordia_strings::Locale;

fn named(raw: &str) -> String {
    Locale::parse(raw).unwrap().to_string()
}

fn chain(raw: &str) -> Vec<String> {
    let locale = Locale::parse(raw).unwrap();
    locale.chain().iter().map(ToString::to_string).collect()
}

#[test]
fn a_locale_takes_each_subtag_in_its_usual_case() {
    assert_eq!(named("fr-ca"), "fr-CA");
    assert_eq!(named("ZH_hant_tw"), "zh-Hant-TW");
    assert_eq!(named("es-419"), "es-419");
    assert_eq!(named("de-DE-1996"), "de-DE-1996");
    assert_eq!(named("sl-ROZAJ-biske"), "sl-rozaj-biske");
}

#[test]
fn extensions_and_private_use_are_left_off() {
    assert_eq!(named("en-US-u-ca-gregory"), "en-US");
    assert_eq!(named("de-x-phonebook"), "de");
}

#[test]
fn what_is_not_a_locale_is_refused() {
    let refused = [
        "",
        "f",
        "french",
        "12",
        "fr-",
        "fr--CA",
        "fr-CA-Latn",
        "fr-CA-US",
        "fr-Latn-Cyrl",
        "fr-CA!",
        "en.UTF-8",
    ];
    for raw in refused {
        assert!(Locale::parse(raw).is_err(), "{raw}");
    }
    let long = format!("en-{}", ["abcdefgh"; 8].join("-"));
    let error = Locale::parse(&long).unwrap_err();
    assert!(error.contains("at most 64 bytes"), "{error}");
}

#[test]
fn a_chain_goes_from_the_locale_to_ever_more_general_ones_then_english() {
    assert_eq!(
        chain("zh-Hant-TW"),
        ["zh-Hant-TW", "zh-Hant", "zh-TW", "zh", "en"]
    );
    assert_eq!(chain("sr-Latn"), ["sr-Latn", "sr", "en"]);
    assert_eq!(chain("de-CH-1901"), ["de-CH-1901", "de-CH", "de", "en"]);
    assert_eq!(chain("fr"), ["fr", "en"]);
    assert_eq!(chain("en-GB"), ["en-GB", "en"]);
    assert_eq!(chain("en"), ["en"]);
}
