//! A theme's images, fonts and sounds: each a file the theme holds, of a type its use takes, and
//! at most [`Limit::ThemeAssetBytes`].

use qordia_core::Limit;
use qordia_manifest::{Issue, Issues, not_blank, within};
use qordia_types::theme_v1::{FontStyle, ThemeAssets, ThemeFont};

use crate::look::{Mode, SystemLook};
use crate::source::{Listed, ThemeFile};

const IMAGES: [&str; 3] = ["svg", "png", "webp"];
const PNG: [&str; 1] = ["png"];
const FONTS: [&str; 4] = ["woff2", "woff", "ttf", "otf"];
const SOUNDS: [&str; 3] = ["wav", "ogg", "mp3"];

/// A theme's assets, each checked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Assets {
    /// The brand's logo.
    pub logo: Option<ThemeFile>,
    /// The logo on dark and high-contrast backgrounds.
    pub logo_dark: Option<ThemeFile>,
    /// The icon of the desk's windows, taskbar buttons and system notifications.
    pub app_icon: Option<ThemeFile>,
    /// The tray's icon on a light taskbar.
    pub tray_icon: Option<ThemeFile>,
    /// The tray's icon on a dark taskbar.
    pub tray_icon_dark: Option<ThemeFile>,
    /// The image shown while the desk starts.
    pub splash: Option<ThemeFile>,
    /// The fonts the tokens name.
    pub fonts: Vec<Font>,
    /// The sound of a new notification.
    pub notification_sound: Option<ThemeFile>,
}

impl Assets {
    /// The tray's icon on the taskbar `look` describes: `trayIconDark` on a dark one, else
    /// `trayIcon`, else `appIcon`. `None` under high contrast, which leaves the tray to the icon of
    /// the desk's windows, so `appIcon` there too when the desk has no icon of its own.
    #[must_use]
    pub fn tray(&self, look: &SystemLook) -> Option<&ThemeFile> {
        if look.high_contrast {
            return None;
        }
        let dark = self.tray_icon_dark.as_ref().filter(|_| look.dark_taskbar);
        dark.or(self.tray_icon.as_ref()).or(self.app_icon.as_ref())
    }

    /// The logo for pages in `mode` on a system that `look` describes: `logoDark` on a dark
    /// background, which dark mode has, and high contrast when the system is dark, else `logo`,
    /// each standing in for the other when the theme has only one.
    #[must_use]
    pub fn logo_on(&self, mode: Mode, look: &SystemLook) -> Option<&ThemeFile> {
        let dark = match mode {
            Mode::Light => false,
            Mode::Dark => true,
            Mode::HighContrast => look.dark,
        };
        let (wanted, other) = if dark {
            (&self.logo_dark, &self.logo)
        } else {
            (&self.logo, &self.logo_dark)
        };
        wanted.as_ref().or(other.as_ref())
    }

    /// The file at `path` if it is one of these assets, as the desk serves no other file of a
    /// theme.
    #[must_use]
    pub fn file(&self, path: &str) -> Option<&ThemeFile> {
        let named = [
            &self.logo,
            &self.logo_dark,
            &self.app_icon,
            &self.tray_icon,
            &self.tray_icon_dark,
            &self.splash,
            &self.notification_sound,
        ];
        let fonts = self.fonts.iter().map(|font| &font.file);
        let mut files = named.into_iter().flatten().chain(fonts);
        files.find(|file| file.as_str() == path)
    }
}

/// One file of a font.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Font {
    /// Its family, as `fontFamily` tokens name it.
    pub family: String,
    /// The file.
    pub file: ThemeFile,
    /// The weights it holds, such as `400` or `400 700`.
    pub weight: String,
    /// Whether it is italic.
    pub italic: bool,
}

/// Checks the assets `record` names against the theme's files, `listed`.
pub(crate) fn assets(
    record: Option<&ThemeAssets>,
    listed: &[Listed],
    issues: &mut Issues,
) -> Assets {
    let Some(record) = record else {
        return Assets::default();
    };
    let mut asset = |path: Option<&String>, at: &str, kinds: &[&str]| {
        path.and_then(|path| file(path, &format!("assets.{at}"), kinds, listed, issues))
    };
    let mut assets = Assets {
        logo: asset(record.logo.as_ref(), "logo", &IMAGES),
        logo_dark: asset(record.logo_dark.as_ref(), "logoDark", &IMAGES),
        app_icon: asset(record.app_icon.as_ref(), "appIcon", &PNG),
        tray_icon: asset(record.tray_icon.as_ref(), "trayIcon", &PNG),
        tray_icon_dark: asset(record.tray_icon_dark.as_ref(), "trayIconDark", &PNG),
        splash: asset(record.splash.as_ref(), "splash", &IMAGES),
        notification_sound: asset(
            record.sounds.as_ref().and_then(|s| s.notification.as_ref()),
            "sounds.notification",
            &SOUNDS,
        ),
        fonts: Vec::new(),
    };
    if within(
        "assets.fonts",
        record.fonts.len(),
        Limit::ThemeFonts,
        "give fewer fonts",
        issues,
    ) {
        let fonts = record.fonts.iter().enumerate();
        assets.fonts = fonts
            .filter_map(|(n, given)| font(given, &format!("assets.fonts[{n}]"), listed, issues))
            .collect();
    }
    assets
}

/// The font `given`, at `at`, when its family, weight and file are all fine.
fn font(given: &ThemeFont, at: &str, listed: &[Listed], issues: &mut Issues) -> Option<Font> {
    let family = not_blank(
        &given.family,
        format!("{at}.family"),
        "name the family",
        issues,
    );
    let weight = given.weight.clone().unwrap_or_else(|| "400".to_owned());
    let weight_fine = is_weight(&weight);
    if !weight_fine {
        let fix = "give a weight from 1 to 1000, such as `400`, or a range, such as `400 700`";
        issues.push(Issue::new(
            format!("{at}.weight"),
            format!("`{weight}` is not a weight"),
            fix,
        ));
    }
    let file = file(&given.src, &format!("{at}.src"), &FONTS, listed, issues)?;
    (family && weight_fine).then(|| Font {
        family: given.family.clone(),
        file,
        weight,
        italic: given.style == Some(FontStyle::Italic),
    })
}

/// The file at `path`, which the theme holds, of one of the types `kinds`, and small enough.
fn file(
    path: &str,
    at: &str,
    kinds: &[&str],
    listed: &[Listed],
    issues: &mut Issues,
) -> Option<ThemeFile> {
    let file = match ThemeFile::parse(path.strip_prefix("./").unwrap_or(path)) {
        Ok(file) => file,
        Err(problem) => {
            issues.push(Issue::new(
                at,
                problem,
                "give a path from qordia-theme.json",
            ));
            return None;
        }
    };
    let Some(found) = listed.iter().find(|l| l.path == file.as_str()) else {
        issues.push(Issue::new(
            at,
            format!("the theme has no file `{file}`"),
            "add it, or fix the path",
        ));
        return None;
    };
    if !kinds.contains(&file.extension().as_str()) {
        let fix = format!("use a file of type {}", kinds.join(", "));
        issues.push(Issue::new(
            at,
            format!("`{file}` is not of a type this takes"),
            fix,
        ));
        return None;
    }
    let bytes = usize::try_from(found.bytes).unwrap_or(usize::MAX);
    within(
        at,
        bytes,
        Limit::ThemeAssetBytes,
        "use a smaller file",
        issues,
    )
    .then_some(file)
}

/// Whether `weight` is a weight from 1 to 1000, or two of them, the lower first.
fn is_weight(weight: &str) -> bool {
    let weights: Vec<Option<u16>> = weight.split(' ').map(|w| w.parse().ok()).collect();
    let fine = |w: &Option<u16>| w.is_some_and(|w| (1..=1000).contains(&w));
    match weights.as_slice() {
        [one] => fine(one),
        [low, high] => fine(low) && fine(high) && low <= high,
        _ => false,
    }
}
