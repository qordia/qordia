//! `Registry::only`: the desk as some of its users have it.

use std::collections::BTreeSet;

use qordia_manifest::Permission;
use qordia_modules::{Lock, Locks, Registry, Slot};
use serde_json::json;

use super::{build, commands, id, ids, keys_of, keys_team, listed};

const NONE: [String; 0] = [];

#[test]
fn a_registry_of_some_modules_is_as_if_the_desk_listed_no_others() {
    let mut first = listed(
        "acme.first",
        &commands(&[("run", Some("Ctrl+K"))], "acme.first"),
    );
    first.entry.roles = BTreeSet::from(["trader".to_owned()]);
    let second = listed(
        "acme.second",
        &commands(&[("run", Some("Ctrl+K")), ("stop", None)], "acme.second"),
    );
    let (mut all, problems) = build(vec![first, second]);
    assert_eq!(problems.len(), 1, "both want Ctrl+K: {problems:?}");
    let team = keys_team(&[("acme.second.stop", "Ctrl+J")]);
    assert_eq!(all.set_team(&team), []);
    all.set_locks(Locks::new(vec![Lock::parse("acme.second.run").unwrap()]));
    let keys = |registry: &Registry| keys_of(registry.commands());
    let [k, j] = ["Ctrl+K", "Ctrl+J"].map(|key| Some(key.to_owned()));
    assert_eq!(keys(&all), [k.clone(), None, j.clone()]);

    let some = all.only(|loaded| loaded.entry.roles.is_empty());
    assert_eq!(ids(&some), ["acme.second"]);
    assert_eq!(keys(&some), [k, j]);
    assert!(some.is_locked("acme.second.run"));
    assert_eq!(all.only(|_| true), all);
}

#[test]
fn a_module_for_some_roles_does_not_show_the_sign_in_page() {
    let brand = json!({"permissions": ["auth.signIn"],
        "contributes": {"slots": ["splash", "sign-in"]}});
    let mut restricted = listed("acme.brand", &brand);
    restricted.entry.roles = BTreeSet::from(["trader".to_owned()]);
    let (registry, problems) = build(vec![restricted, listed("acme.other", &brand)]);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems[0].contains("nobody has a role before they sign in"),
        "{}",
        problems[0]
    );
    let brand = registry.module(&id("acme.brand")).unwrap();
    assert!(!brand.granted.contains(&Permission::AuthSignIn));
    let shows = registry.slot(Slot::SignIn).unwrap();
    assert_eq!(shows.module.id, id("acme.other"));
}

#[test]
fn only_modules_one_user_can_have_together_share_a_permission() {
    let resolves = json!({"permissions": ["intents.resolve"]});
    let for_role = |id: &str, role: &str| {
        let mut module = listed(id, &resolves);
        module.entry.roles = BTreeSet::from([role.to_owned()]);
        module
    };
    let (trader, risk) = (
        || for_role("acme.one", "trader"),
        || for_role("acme.two", "risk"),
    );
    assert_eq!(build(vec![trader(), risk()]).1, NONE);
    let (_, problems) = build(vec![trader(), risk(), listed("acme.three", &resolves)]);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("`acme.one` has `intents.resolve` too"));
}
