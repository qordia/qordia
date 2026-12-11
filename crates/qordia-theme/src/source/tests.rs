use super::*;

#[test]
fn files_stay_inside_the_theme() {
    for good in ["qordia-theme.json", "assets/logo.svg", "a b/c.d.png"] {
        assert_eq!(ThemeFile::parse(good).unwrap().as_str(), good);
    }
    let long = "a".repeat(Limit::BundlePathBytes.max() + 1);
    for bad in [
        "",
        "/etc/passwd",
        "a//b",
        "./a",
        "a/../b",
        "..",
        "C:/x",
        "a\\b",
        "a\nb",
        "con.json",
        "a./b",
        "a /b",
        "a*b",
        &long,
    ] {
        assert!(ThemeFile::parse(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn siblings_resolve_from_the_file_s_folder() {
    let resolver = ThemeFile::parse("tokens/theme.resolver.json").unwrap();
    let sibling = |relative: &str| resolver.sibling(relative).map(|f| f.to_string());
    assert_eq!(
        sibling("light.tokens.json").unwrap(),
        "tokens/light.tokens.json"
    );
    assert_eq!(sibling("./a/b.json").unwrap(), "tokens/a/b.json");
    assert_eq!(sibling("../base.json").unwrap(), "base.json");
    assert!(sibling("../../outside.json").is_err());
    assert!(sibling("a//b.json").is_err());
    assert!(sibling("/abs.json").is_err());
}

#[test]
fn extensions_and_names() {
    let file = |path: &str| ThemeFile::parse(path).unwrap();
    assert_eq!(file("a/Logo.SVG").extension(), "svg");
    assert_eq!(file("a/LICENSE").extension(), "");
    assert_eq!(file("a/.npmrc").extension(), "");
    assert_eq!(file("a/b.tar.gz").name(), "b.tar.gz");
}

#[test]
fn memory_themes_list_and_read_within_their_caps() {
    let mut theme = MemoryTheme::default();
    theme.insert("a.json", b"{}".to_vec());
    let listed = theme.list(1).unwrap();
    assert_eq!(
        listed,
        [Listed {
            path: "a.json".to_owned(),
            bytes: 2
        }]
    );
    let file = ThemeFile::parse("a.json").unwrap();
    assert_eq!(theme.list(0), Err(SourceError::TooLarge));
    assert_eq!(theme.read(&file, 2).unwrap(), b"{}");
    assert_eq!(theme.read(&file, 1), Err(SourceError::TooLarge));
    let missing = ThemeFile::parse("b.json").unwrap();
    assert_eq!(theme.read(&missing, 9), Err(SourceError::Missing));
    assert_eq!(
        SourceError::Unreadable("locked".to_owned()).to_string(),
        "locked"
    );
}
