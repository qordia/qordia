//! The runtime's own settings, which it declares as a module declares its own, under
//! [`DESK_ID`](crate::DESK_ID).

use std::collections::BTreeMap;

use qordia_manifest::ModeChoice;
use qordia_types::module_manifest_v1::{Setting, SettingType};
use qordia_windows::Snapping;
use serde_json::Value;

/// The name of the mode the desk shows unless the system asks for high contrast: `system`,
/// `light` or `dark`.
pub const THEME_MODE: &str = "themeMode";

/// The name of the locale of the desk's strings: [`SYSTEM_LOCALE`], or one the desk has strings
/// for, such as `fr-CA`.
pub const LOCALE: &str = "locale";

/// The value of [`LOCALE`] that takes the system's locale.
pub const SYSTEM_LOCALE: &str = "system";

/// The name of whether an app window has the number of its user channel, on its colour, as the icon
/// before its title.
pub const CHANNEL_ICON: &str = "channelIcon";

/// The name of whether an app window has the name of its user channel after its title.
pub const CHANNEL_NAME: &str = "channelName";

/// The name of whether an app window has the colour of its user channel on its border.
pub const CHANNEL_BORDER: &str = "channelBorder";

/// The name of whether windows of apps meet as the user drags them, and stay together.
pub const SNAP_WINDOWS: &str = "snapWindows";

/// The name of how near their edges meet, in logical pixels.
pub const SNAP_DISTANCE: &str = "snapDistance";

/// The name of whether windows of apps can share a frame as its tabs.
pub const TABS: &str = "tabs";

/// The name of whether a tab has its app's icon.
pub const TAB_ICONS: &str = "tabIcons";

/// The name of whether a tab has a button that closes it.
pub const TAB_CLOSE_BUTTONS: &str = "tabCloseButtons";

/// The name of whether a tab has a dot in the colour of its user channel.
pub const TAB_CHANNELS: &str = "tabChannels";

/// The locale every module has its strings in.
const ENGLISH: &str = "en";

/// The runtime's own settings, by name. The desk's own value of each is in its manifest, such as
/// `theme.mode`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Own(pub(crate) BTreeMap<&'static str, Setting>);

impl Default for Own {
    /// Those of a desk with no strings but English.
    fn default() -> Self {
        declare([])
    }
}

/// The runtime's own settings, for a desk with strings in `locales` besides English.
pub(crate) fn declare<'a>(locales: impl IntoIterator<Item = &'a str>) -> Own {
    let modes = [ModeChoice::System, ModeChoice::Light, ModeChoice::Dark];
    let theme_mode = choice(
        ModeChoice::default().to_string(),
        "Theme",
        "Light or dark, or as the system is.",
        modes.map(|mode| mode.to_string()).into(),
    );
    let mut offered: Vec<&str> = locales.into_iter().filter(|l| *l != ENGLISH).collect();
    offered.sort_unstable();
    offered.dedup();
    let values = [SYSTEM_LOCALE, ENGLISH].into_iter().chain(offered);
    let locale = choice(
        SYSTEM_LOCALE.to_owned(),
        "Language",
        "The language of the desk's own windows, or the system's.",
        values.map(str::to_owned).collect(),
    );
    let icon = switch(
        true,
        "Channel icon on windows",
        "Whether a window has its channel's number and colour before its title, on Windows.",
    );
    let name = switch(
        false,
        "Channel name on windows",
        "Whether a window has its channel's name after its title.",
    );
    let border = switch(
        false,
        "Channel colour around windows",
        "Whether a window has its channel's colour on its border, on Windows 11.",
    );
    let mut own = BTreeMap::from([
        (THEME_MODE, theme_mode),
        (LOCALE, locale),
        (CHANNEL_ICON, icon),
        (CHANNEL_NAME, name),
        (CHANNEL_BORDER, border),
    ]);
    own.extend(together());
    Own(own)
}

/// Those of how windows belong together.
fn together() -> [(&'static str, Setting); 6] {
    let snap = switch(
        true,
        "Snap windows together",
        "Whether windows meet each other's edges as you drag them, and then stay together, on Windows.",
    );
    let (least, most) = Snapping::DISTANCES.into_inner();
    let distance = Setting {
        minimum: Some(least),
        maximum: Some(most),
        ..setting(
            SettingType::Integer,
            Snapping::DISTANCE.into(),
            "Snapping distance",
            "How near the edges of windows meet, in pixels.",
        )
    };
    let tabs = switch(
        true,
        "Tabs",
        "Whether windows can share one frame, each a tab of it, on Windows.",
    );
    let icons = switch(true, "Icons on tabs", "Whether a tab has its app's icon.");
    let close = switch(
        true,
        "Close buttons on tabs",
        "Whether a tab has a button that closes it.",
    );
    let channels = switch(
        true,
        "Channels on tabs",
        "Whether a tab has a dot in its channel's colour.",
    );
    [
        (SNAP_WINDOWS, snap),
        (SNAP_DISTANCE, distance),
        (TABS, tabs),
        (TAB_ICONS, icons),
        (TAB_CLOSE_BUTTONS, close),
        (TAB_CHANNELS, channels),
    ]
}

/// A setting that is on or off, `default` unless set.
fn switch(default: bool, title: &str, about: &str) -> Setting {
    setting(SettingType::Boolean, default.into(), title, about)
}

/// A setting whose value is one of `values`, `default` unless set.
fn choice(default: String, title: &str, about: &str, values: Vec<String>) -> Setting {
    Setting {
        enum_: values.into_iter().map(Value::from).collect(),
        ..setting(SettingType::String, default.into(), title, about)
    }
}

fn setting(type_: SettingType, default: Value, title: &str, about: &str) -> Setting {
    Setting {
        type_,
        default,
        title: Some(title.to_owned()),
        description: Some(about.to_owned()),
        enum_: Vec::new(),
        minimum: None,
        maximum: None,
        scope: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::check_value;

    #[test]
    fn the_desk_declares_its_mode_as_a_module_would() {
        let own = Own::default().0;
        let mode = &own[THEME_MODE];
        assert_eq!(check_value(mode, &mode.default), Ok(()));
        assert!(check_value(mode, &Value::from("dark")).is_ok());
        assert!(check_value(mode, &Value::from("high-contrast")).is_err());
    }

    #[test]
    fn the_desk_offers_the_system_s_locale_english_and_each_it_has_strings_for() {
        let own = declare(["fr", "en", "de-CH", "fr"]).0;
        let locale = &own[LOCALE];
        let offered = ["system", "en", "de-CH", "fr"].map(Value::from);
        assert_eq!(locale.enum_, offered);
        assert_eq!(locale.default, Value::from("system"));
        assert!(check_value(locale, &Value::from("es")).is_err());
    }
}
