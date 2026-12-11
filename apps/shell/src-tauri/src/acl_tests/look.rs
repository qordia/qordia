//! Acceptance: every app reads the desk's look and picks the user's mode, unless policy locks it.

use qordia_modules::{Lock, Locks};
use serde_json::{Value, json};

use super::{NEWS, desk, desk_locking, invoke, label};

const THEME: &str = "plugin:qordia|get_theme";
const THEME_MODE: &str = "plugin:qordia|set_theme_mode";

#[test]
fn every_app_reads_the_desks_look_and_picks_its_mode() {
    let desk = desk();
    let news = label(&desk, "news");
    let look = invoke(&desk, &news, NEWS, THEME, json!({})).unwrap();
    assert_eq!(look["choice"], "system");
    let picked = invoke(&desk, &news, NEWS, THEME_MODE, json!({ "mode": "dark" }));
    assert_eq!(picked, Ok(Value::Null));
    let look = invoke(&desk, &news, NEWS, THEME, json!({})).unwrap();
    assert_eq!(
        (&look["choice"], &look["mode"]),
        (&json!("dark"), &json!("dark"))
    );
}

#[test]
fn a_page_hears_that_policy_locks_the_mode() {
    let mode = Lock::parse("qordia.desk.themeMode").unwrap();
    let desk = desk_locking(Locks::new(vec![mode]));
    let news = label(&desk, "news");
    let look = invoke(&desk, &news, NEWS, THEME, json!({})).unwrap();
    assert_eq!(look["locked"], true);
    let refused = invoke(&desk, &news, NEWS, THEME_MODE, json!({ "mode": "dark" })).unwrap_err();
    let refused: Value = serde_json::from_str(&refused).unwrap();
    assert_eq!(refused["code"], "permission_denied");
    assert_eq!(refused["details"], json!({ "lockedBy": "policy" }));
}
