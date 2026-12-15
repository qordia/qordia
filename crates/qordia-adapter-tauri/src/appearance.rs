//! How the operating system asks apps to look, read whenever the desk asks: on Windows, from its
//! UI settings and accessibility settings, and on macOS from its defaults, its accent and its
//! display settings. Elsewhere the desk sees a light system.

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
        #[cfg(target_os = "macos")]
        return macos_look();
        #[cfg(not(any(windows, target_os = "macos")))]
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
        more_contrast: false,
        accent: or_default("accent", SHADES.into_iter().map(rgb).collect()),
        reduced_motion: or_default("animations", ui.AnimationsEnabled().map(|on| !on)),
        transparency: draws_backdrops()
            && or_default("transparency effects", ui.AdvancedEffectsEnabled()),
        dark_taskbar: dark_taskbar(),
    })
}

/// What macOS asks for: its dark mode, rather than the one the desk gives its windows; "Increase
/// contrast", in the theme's own colours; its accent, which has no shades; and "Reduce motion".
/// The menu bar, which holds the tray, takes the mode, and no window shows a backdrop.
#[cfg(target_os = "macos")]
fn macos_look() -> SystemLook {
    use objc2::rc::autoreleasepool;
    use objc2_app_kit::{NSColor, NSColorSpace, NSWorkspace};
    use objc2_foundation::{NSUserDefaults, ns_string};
    use qordia_theme::Srgb8;

    // The desk may ask from a thread with no pool to free what AppKit makes.
    autoreleasepool(|_| {
        // There is none while the system is light.
        let style =
            NSUserDefaults::standardUserDefaults().stringForKey(ns_string!("AppleInterfaceStyle"));
        let dark = style.is_some_and(|style| style.to_string() == "Dark");
        let accent =
            NSColor::controlAccentColor().colorUsingColorSpace(&NSColorSpace::sRGBColorSpace());
        let rgb = |c: &NSColor| {
            Srgb8::from_unit([c.redComponent(), c.greenComponent(), c.blueComponent()])
        };
        let workspace = NSWorkspace::sharedWorkspace();
        SystemLook {
            dark,
            high_contrast: false,
            more_contrast: workspace.accessibilityDisplayShouldIncreaseContrast(),
            accent: accent.as_deref().map(rgb).into_iter().collect(),
            reduced_motion: workspace.accessibilityDisplayShouldReduceMotion(),
            transparency: draws_backdrops(),
            dark_taskbar: dark,
        }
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
