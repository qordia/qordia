//! How the operating system asks apps to look, read whenever the desk asks: on Windows, from its
//! UI settings and accessibility settings. Elsewhere the desk sees a light system for now; macOS
//! follows in E9.

use qordia_theme::{SystemAppearance, SystemLook};

/// The operating system's look. Adapter of [`SystemAppearance`].
#[derive(Debug, Default)]
pub struct SystemLookReader;

impl SystemAppearance for SystemLookReader {
    fn look(&self) -> SystemLook {
        #[cfg(windows)]
        return windows_look().unwrap_or_else(|error| {
            tracing::debug!(%error, "cannot read the system's look");
            SystemLook::default()
        });
        #[cfg(not(windows))]
        SystemLook::default()
    }
}

/// What Windows asks for: a dark mode where its text is light, its accent and the shades of it
/// the desk may choose from, the accent first, then darker ones, then lighter ones; whether its
/// windows may show a backdrop; and whether its taskbar is dark.
#[cfg(windows)]
fn windows_look() -> windows::core::Result<SystemLook> {
    use qordia_theme::Srgb8;
    use windows::UI::ViewManagement::{AccessibilitySettings, UIColorType, UISettings};

    const SHADES: [UIColorType; 7] = [
        UIColorType::Accent,
        UIColorType::AccentDark1,
        UIColorType::AccentDark2,
        UIColorType::AccentDark3,
        UIColorType::AccentLight1,
        UIColorType::AccentLight2,
        UIColorType::AccentLight3,
    ];
    let ui = UISettings::new()?;
    let rgb = |kind: UIColorType| {
        ui.GetColorValue(kind).map(|color| Srgb8 {
            red: color.R,
            green: color.G,
            blue: color.B,
        })
    };
    // As Windows' own guidance tells a light colour from a dark one.
    let light = |c: Srgb8| 5 * u32::from(c.green) + 2 * u32::from(c.red) + u32::from(c.blue) > 1024;
    let contrast = AccessibilitySettings::new().and_then(|settings| settings.HighContrast());
    // Each on its own, as older versions of Windows lack some.
    Ok(SystemLook {
        dark: or_default("dark mode", rgb(UIColorType::Foreground).map(light)),
        high_contrast: or_default("high contrast", contrast),
        accent: or_default("accent", SHADES.into_iter().map(rgb).collect()),
        reduced_motion: or_default("animations", ui.AnimationsEnabled().map(|on| !on)),
        transparency: draws_backdrops()
            && or_default("transparency effects", ui.AdvancedEffectsEnabled()),
        dark_taskbar: dark_taskbar(),
    })
}

/// Whether the taskbar is dark: unless Windows says it uses a light theme, as Windows 10 before
/// 1903 never does.
#[cfg(windows)]
fn dark_taskbar() -> bool {
    use winsafe::{HKEY, RegistryValue, co};

    let light = HKEY::CURRENT_USER.RegGetValue(
        Some(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
        Some("SystemUsesLightTheme"),
        co::RRF::RT_REG_DWORD,
    );
    !matches!(light, Ok(RegistryValue::Dword(on)) if on != 0)
}

/// Whether the system can draw a backdrop behind a window at all: from Windows 11 22H2, build
/// 22621. Elsewhere a see-through window would show the desktop through its page.
pub(crate) fn draws_backdrops() -> bool {
    #[cfg(windows)]
    return windows_version::OsVersion::current().build >= 22_621;
    #[cfg(not(windows))]
    false
}

/// What Windows answers of `what`, else as if it has no such setting.
#[cfg(windows)]
fn or_default<T: Default>(what: &str, read: windows::core::Result<T>) -> T {
    read.unwrap_or_else(|error| {
        tracing::debug!(%error, what, "cannot read the system's look");
        T::default()
    })
}
