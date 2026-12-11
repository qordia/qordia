//! A desk's theme as it runs: its layers, owned, which resolve in every mode.

use qordia_theme::{Layers, ThemeStack};
use serde_json::json;

use crate::support::{DEFAULT, Files, has, lines, tree};

#[test]
#[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
fn a_stack_shows_its_package_and_refuses_tokens_that_do_not_resolve() {
    let brand = Files::default_theme()
        .edit("qordia-theme.json", |m| m["id"] = json!("acme.brand"))
        .load()
        .unwrap();
    let stack = ThemeStack::new(DEFAULT.clone(), Some(brand), None).unwrap();
    assert_eq!(stack.package().id(), "acme.brand");
    assert_eq!(
        ThemeStack::plain(DEFAULT.clone()).package().id(),
        DEFAULT.id()
    );
    assert!(matches!(stack.layers(), Layers { desk: None, .. }));

    let broken = tree(&json!({ "color": { "accent": { "$value": "{color.nope}" } } }));
    let error = ThemeStack::new(DEFAULT.clone(), None, Some(broken)).unwrap_err();
    has(&lines(error.issues()), "`{color.nope}` names nothing");
}
