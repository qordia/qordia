//! Where the team's defaults are.

use qordia_manifest::parse;
use url::Url;

use crate::support::{issues, local, manifest};

#[test]
fn a_teams_defaults_are_beside_the_manifest_or_at_a_url_maybe_pinned() {
    let team = |json: &str| {
        let top = format!(r#", "team": {json}"#);
        let parsed = parse(manifest("", "", &top).as_bytes(), &local()).unwrap();
        parsed.team().cloned().unwrap()
    };
    let beside = team(r#"{"source": "./team.json"}"#);
    let file = Url::parse("file:///C:/desk/team.json").unwrap();
    assert_eq!((beside.url, beside.integrity), (file, None));
    let integrity = format!("sha512-{}", "A".repeat(86) + "==");
    let pinned = team(&format!(
        r#"{{"source": "https://admin.acme.example/team.json", "integrity": "{integrity}"}}"#
    ));
    assert_eq!(pinned.url.as_str(), "https://admin.acme.example/team.json");
    assert!(pinned.integrity.is_some());
    let none = parse(manifest("", "", "").as_bytes(), &local()).unwrap();
    assert_eq!(none.team(), None);
}

#[test]
fn a_teams_defaults_from_a_folder_plain_http_or_a_bad_hash_are_refused() {
    for (team, path) in [
        (r#"{"source": "./teams/"}"#, "team.source"),
        (
            r#"{"source": "http://admin.acme.example/team.json"}"#,
            "team.source",
        ),
        (r#"{"source": "../team.json"}"#, "team.source"),
        (
            r#"{"source": "./team.json", "integrity": "sha256-x"}"#,
            "team.integrity",
        ),
    ] {
        let found = issues(&manifest("", "", &format!(r#", "team": {team}"#)));
        assert_eq!(found[0].path, path, "{team}");
    }
}
