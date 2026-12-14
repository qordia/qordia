//! The roles whose users have an app or a module.

use std::collections::BTreeSet;

use qordia_manifest::parse;

use crate::support::{BLOTTER, issues, local, manifest};

const AUTH: &str = r#", "auth": {"issuer": "https://login.acme.example", "clientId": "desk",
    "roles": {"grants": {"trader": ["g1"], "risk": ["g2"]}}}"#;

/// The blotter and the dock, each for `roles`, on a desk with `top` fields too.
fn listing(roles: &str, top: &str) -> String {
    let app = BLOTTER.replace(r#""type""#, &format!(r#""roles": {roles}, "type""#));
    let dock = format!(r#", "modules": [{{"source": "@qordia/dock", "roles": {roles}}}]{top}"#);
    manifest(&app, "", &dock)
}

#[test]
fn apps_and_modules_are_for_the_roles_they_list() {
    let text = listing(r#"["risk", "trader"]"#, AUTH);
    let desk = parse(text.as_bytes(), &local()).unwrap();
    let both = BTreeSet::from(["risk".to_owned(), "trader".to_owned()]);
    assert_eq!(desk.apps()[0].roles, both);
    assert_eq!(desk.modules()[0].roles, both);
    let open = parse(manifest(BLOTTER, "", AUTH).as_bytes(), &local()).unwrap();
    assert!(open.apps()[0].roles.is_empty());
}

#[test]
fn a_role_the_desk_does_not_grant_is_a_problem() {
    let grantless = r#", "auth": {"issuer": "https://login.acme.example", "clientId": "desk"}"#;
    for (roles, top, at) in [
        (r#"["trader", "ops"]"#, AUTH, "roles[1]"),
        (r#"["trader"]"#, grantless, "roles[0]"),
        (r#"["trader"]"#, "", "roles[0]"),
        // A list left empty by mistake would otherwise open the app to everyone.
        ("[]", AUTH, "roles"),
    ] {
        let found = issues(&listing(roles, top));
        let paths: Vec<&str> = found.iter().map(|i| i.path.as_str()).collect();
        let expected = [format!("apps[0].{at}"), format!("modules[0].{at}")];
        assert_eq!(paths, expected, "{roles} {top}");
    }
}

#[test]
fn the_admins_of_the_teams_layouts_are_roles_of_the_desk() {
    let admins = |listed: &str| {
        let auth = AUTH.replace(
            r#""roles": {"#,
            &format!(r#""roles": {{"admins": {listed}, "#),
        );
        manifest(BLOTTER, "", &auth)
    };
    let roles = |text: &str| {
        let desk = parse(text.as_bytes(), &local()).unwrap();
        desk.auth().unwrap().roles.clone().unwrap().admins
    };
    assert_eq!(
        roles(&admins(r#"["risk"]"#)),
        BTreeSet::from(["risk".to_owned()])
    );
    assert!(
        roles(&manifest(BLOTTER, "", AUTH)).is_empty(),
        "nobody by default"
    );
    let found = issues(&admins(r#"["risk", "ops"]"#));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].path, "auth.roles.admins[1]");
}
