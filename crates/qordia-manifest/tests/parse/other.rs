//! Apps of `type` `other`: programs that run outside the desk and join it over the local bridge.

use qordia_manifest::{AppSource, parse};

use crate::support::{BLOTTER, issues, local, manifest};

const PRICES: &str = r#"{"appId": "prices", "title": "Prices", "type": "other", "details": {},
    "permissions": ["state.shared"], "interop": {"intents": {"listensFor": {"GetPrice": {"contexts": ["fdc3.instrument"]}}}}}"#;

#[test]
fn an_app_of_type_other_has_no_window_but_an_identity_and_intents() {
    let text = manifest(&[BLOTTER, PRICES].join(","), "", "");
    let parsed = parse(text.as_bytes(), &local()).unwrap();
    let prices = &parsed.apps()[1];
    assert_eq!(prices.source, AppSource::Bridge);
    assert!(prices.source.joins() && !prices.source.is_web());
    assert!(parsed.apps()[0].source.is_web());
    assert!(prices.intents.contains_key("GetPrice"));
    assert_eq!(prices.permissions.len(), 1);
}

#[test]
fn details_must_match_the_type() {
    let web = r#"{"appId": "a", "title": "A", "type": "web", "details": {}}"#;
    let other = r#"{"appId": "b", "title": "B", "type": "other", "details": {"url": "https://b.example/"}}"#;
    let found = issues(&manifest(&[web, other].join(","), "", ""));
    let paths: Vec<&str> = found.iter().map(|i| i.path.as_str()).collect();
    assert_eq!(paths, ["apps[0].details", "apps[1].details.url"]);
    assert_eq!(found[0].problem, "a web app needs the `url` it loads from");
    assert!(
        found[1].fix.contains(r#""details": {}"#),
        "{}",
        found[1].fix
    );
    let misspelt =
        r#"{"appId": "a", "title": "A", "type": "web", "details": {"ulr": "a/index.html"}}"#;
    let found = issues(&manifest(misspelt, "", ""));
    assert_eq!(found[0].path, "apps[0].details.ulr");
    assert!(
        found[0].problem.contains("unknown field `ulr`"),
        "{}",
        found[0].problem
    );
}

#[test]
fn an_app_of_type_other_has_none_of_a_windows_fields() {
    let windowed = r#"{"appId": "b", "title": "B", "type": "other", "details": {},
        "window": {"width": 400}, "session": "s", "protection": {"capture": "block"}, "theme": {"inject": "off"}}"#;
    let found = issues(&manifest(windowed, "", ""));
    let paths: Vec<&str> = found.iter().map(|i| i.path.as_str()).collect();
    let windowed = ["window", "session", "protection", "theme"].map(|f| format!("apps[0].{f}"));
    assert_eq!(paths, windowed);
    assert!(found.iter().all(|i| i.fix == "remove it"));
}

#[test]
fn a_workspace_opens_only_web_apps() {
    let workspaces =
        r#", "workspaces": [{"id": "a", "title": "A", "apps": [{"appId": "prices"}]}]"#;
    let found = issues(&manifest(&[BLOTTER, PRICES].join(","), "", workspaces));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].path, "workspaces[0].apps[0].appId");
    assert!(
        found[0]
            .fix
            .contains("the desk opens no window of any other"),
        "{}",
        found[0].fix
    );
}
