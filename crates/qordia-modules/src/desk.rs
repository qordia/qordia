//! The runtime's own settings, which it declares as a module declares its own, under
//! [`DESK_ID`](crate::DESK_ID).

use std::collections::BTreeMap;
use std::sync::LazyLock;

use qordia_manifest::ModeChoice;
use qordia_types::module_manifest_v1::{Setting, SettingType};
use serde_json::Value;

/// The name of the mode the desk shows unless the system asks for high contrast: `system`,
/// `light` or `dark`.
pub const THEME_MODE: &str = "themeMode";

/// The runtime's own settings, by name. The desk's own value of each is in its manifest, such as
/// `theme.mode`.
static OWN: LazyLock<BTreeMap<&str, Setting>> = LazyLock::new(declare);

/// The runtime's own setting `name`, and its declaration.
pub(crate) fn own_declaration(name: &str) -> Option<(&'static str, &'static Setting)> {
    OWN.get_key_value(name)
        .map(|(name, setting)| (*name, setting))
}

/// Each of the runtime's own settings, by name, and its declaration.
pub(crate) fn own_declarations() -> impl Iterator<Item = (&'static str, &'static Setting)> {
    OWN.iter().map(|(name, setting)| (*name, setting))
}

fn declare() -> BTreeMap<&'static str, Setting> {
    let modes = [ModeChoice::System, ModeChoice::Light, ModeChoice::Dark];
    let theme_mode = Setting {
        type_: SettingType::String,
        default: Value::from(ModeChoice::default().to_string()),
        title: Some("Theme".to_owned()),
        description: Some("Light or dark, or as the system is.".to_owned()),
        enum_: modes.map(|mode| Value::from(mode.to_string())).into(),
        minimum: None,
        maximum: None,
        scope: None,
    };
    BTreeMap::from([(THEME_MODE, theme_mode)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::check_value;

    #[test]
    fn the_desk_declares_its_mode_as_a_module_would() {
        let (_, mode) = own_declaration(THEME_MODE).unwrap();
        assert_eq!(check_value(mode, &mode.default), Ok(()));
        assert!(check_value(mode, &Value::from("dark")).is_ok());
        assert!(check_value(mode, &Value::from("high-contrast")).is_err());
    }
}
