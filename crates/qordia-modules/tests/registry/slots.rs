//! `Registry::slot`: which module shows each screen of the desk in place of the runtime's own.

use std::collections::BTreeSet;

use qordia_manifest::Permission;
use qordia_modules::Slot;
use serde_json::json;

use super::{build, id, listed};

#[test]
fn the_first_module_in_the_desks_order_that_fills_a_slot_shows_it() {
    let brand = json!({"permissions": ["auth.signIn"],
        "contributes": {"slots": ["splash", "sign-in"]}});
    let welcome = json!({"contributes": {"slots": ["empty-workspace"]}});
    let (registry, problems) = build(vec![
        listed("acme.welcome", &welcome),
        listed("acme.brand", &brand),
        listed("acme.other", &brand),
        listed("acme.again", &welcome),
    ]);
    let shows = |slot| registry.slot(slot).map(|loaded| loaded.module.id.clone());
    assert_eq!(shows(Slot::Splash), Some(id("acme.brand")));
    assert_eq!(shows(Slot::SignIn), Some(id("acme.brand")));
    assert_eq!(shows(Slot::EmptyWorkspace), Some(id("acme.welcome")));
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems[0].starts_with("module `acme.other`: `acme.brand` has `auth.signIn` too"),
        "{}",
        problems[0]
    );
}

#[test]
fn a_desk_that_does_not_grant_auth_sign_in_shows_the_runtimes_own_sign_in_page() {
    let brand = json!({"permissions": ["auth.signIn"],
        "contributes": {"slots": ["splash", "sign-in"]}});
    let mut ceiled = listed("acme.brand", &brand);
    ceiled.entry.permissions = Some(BTreeSet::new());
    let (registry, problems) = build(vec![ceiled]);
    assert_eq!(problems, Vec::<String>::new());
    let brand = registry.module(&id("acme.brand")).unwrap();
    assert!(!brand.granted.contains(&Permission::AuthSignIn));
    assert!(registry.slot(Slot::SignIn).is_none());
    assert!(
        registry.slot(Slot::Splash).is_some(),
        "it needs no permission"
    );
}
