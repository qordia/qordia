use std::collections::BTreeMap;

use proptest::prelude::*;
use qordia_strings::{Entries, Locale, Message, Strings};

/// A locale's name from its parts, in any case, joined by `-` or `_`.
fn raw_locale() -> impl Strategy<Value = String> {
    let language = "[a-zA-Z]{2,3}";
    let script = proptest::option::of("[a-zA-Z]{4}");
    let region = proptest::option::of(prop_oneof!["[a-zA-Z]{2}", "[0-9]{3}"]);
    let variants = proptest::collection::vec("[a-zA-Z0-9]{5,8}", 0..3);
    let joiner = prop_oneof![Just('-'), Just('_')];
    (language, script, region, variants, joiner).prop_map(|(l, s, r, v, j)| {
        let parts = [Some(l), s, r].into_iter().flatten().chain(v);
        parts.collect::<Vec<_>>().join(&j.to_string())
    })
}

/// Whether `general` is `specific` with some of its subtags left out, its language kept.
fn dropped_from(general: &str, specific: &str) -> bool {
    let mut subtags = specific.split('-');
    let mut kept = general.split('-');
    let same_language = kept.next() == subtags.next();
    same_language && kept.all(|subtag| subtags.any(|other| other == subtag))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(if cfg!(miri) { 4 } else { 256 }))]

    #[test]
    fn a_chain_starts_with_its_locale_ends_in_english_and_each_is_more_general(raw in raw_locale()) {
        let locale = Locale::parse(&raw).unwrap();
        prop_assert_eq!(Locale::parse(locale.as_str()), Ok(locale.clone()));
        let (chain, english) = (locale.chain(), Locale::fallback());
        prop_assert_eq!(chain.first(), Some(&locale));
        prop_assert_eq!(chain.last().map(Locale::as_str), Some(english.as_str()));
        let mut seen = std::collections::BTreeSet::new();
        for later in &chain {
            prop_assert!(seen.insert(later.as_str()), "{} twice", later);
            prop_assert!(dropped_from(later.as_str(), locale.as_str()) || *later == english);
        }
    }

    #[test]
    fn the_last_string_given_for_a_key_and_locale_wins(
        given in proptest::collection::vec((0..3_usize, 0..4_usize, any::<u8>()), 0..24),
    ) {
        let locales = ["en", "fr", "fr-CA"].map(|raw| Locale::parse(raw).unwrap());
        let keys = ["a.b.c", "a.b.d", "a.e.c", "z.y.x"];
        let mut strings = Strings::default();
        let mut expected = BTreeMap::new();
        for (locale, key, value) in given {
            let entries = Entries::from([(keys[key].to_owned(), Message::String(value.to_string()))]);
            strings.add(locales[locale].clone(), entries);
            expected.insert((locale, key), value.to_string());
        }
        for (locale_at, locale) in locales.iter().enumerate() {
            for (key_at, key) in keys.iter().enumerate() {
                let (module, name) = key.rsplit_once('.').unwrap();
                let found = strings.of_module(module, std::slice::from_ref(locale));
                let found = found.get(locale.as_str()).and_then(|entries| entries.get(name));
                let wanted = expected.get(&(locale_at, key_at)).cloned().map(Message::String);
                prop_assert_eq!(found, wanted.as_ref());
            }
        }
    }
}
