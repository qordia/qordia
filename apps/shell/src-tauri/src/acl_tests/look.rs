//! Acceptance: every app reads the desk's look and picks the user's mode.

use serde_json::{Value, json};

use super::{NEWS, desk, invoke, label};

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
