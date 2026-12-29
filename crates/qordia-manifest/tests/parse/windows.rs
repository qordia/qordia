//! How the desk's windows behave.

use qordia_manifest::{DeskWindows, parse};

use crate::support::{issues, local, manifest};

/// A manifest whose windows are as `json` has it.
fn with(json: &str) -> String {
    manifest("", "", &format!(r#", "windows": {json}"#))
}

#[test]
fn windows_belong_together_as_the_desk_has_it_or_as_by_default() {
    let windows = |text: &str| parse(text.as_bytes(), &local()).unwrap().windows().clone();
    assert_eq!(windows(&manifest("", "", "")), DeskWindows::default());
    let off = windows(&with(
        r#"{"snap": false, "snapDistance": 48, "tabs": false, "tabIcons": true}"#,
    ));
    assert_eq!((off.snap, off.snap_distance), (Some(false), Some(48)));
    assert_eq!((off.tabs, off.tab_icons), (Some(false), Some(true)));
}

#[test]
fn a_distance_out_of_range_is_refused() {
    for distance in ["3", "49", "-12"] {
        let found = issues(&with(&format!(r#"{{"snapDistance": {distance}}}"#)));
        assert_eq!(found[0].path, "windows.snapDistance");
        assert_eq!(found[0].fix, "use 4 to 48");
    }
}
