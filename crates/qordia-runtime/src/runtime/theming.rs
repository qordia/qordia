//! The desk's look: its theme, resolved for the mode it shows, which the system's look and the
//! user's choice of mode change, and telling every page when it does.

use qordia_core::{AppId, AppKey, CoreError, lock};
use qordia_manifest::ModeChoice;
use qordia_modules::{DESK_ID, THEME_MODE, setting_id};
use qordia_theme::{Backdrop, Mode, Resolved, SystemLook, ThemeFile, ThemeStack};
use qordia_types::module_manifest_v1::SettingScope;
use qordia_types::theme_changed_v1::{
    ThemeChanged, ThemeChangedType, ThemeInfo, ThemeMode, ThemeState,
};
use qordia_types::theme_tokens_v1::ThemeTokens;
use qordia_windows::{Frame, FrameColors, PageFont, PageTheme, Scheme};
use qordia_workspace::{SettingKey, SettingOf, UserKey};
use serde::Deserialize;
use serde_json::Value;

use super::Runtime;
use super::calls::read;
use crate::error::RuntimeError;
use crate::events::Event;

/// What the desk last saw of the system, and last told pages.
#[derive(Default)]
pub(super) struct Appearance {
    look: SystemLook,
    shown: Option<ThemeState>,
    /// The theme's icon the tray was given, or `None` for the windows' icon, which it starts with.
    tray: Option<ThemeFile>,
}

impl Runtime {
    /// The desk's theme is `theme`, in place of Qordia's default.
    #[must_use]
    pub fn with_theme(mut self, theme: ThemeStack) -> Self {
        self.theme = Some(theme);
        self
    }

    /// Whether the desk's own icon, its manifest's `platform.icon`, `loaded`: if it did, the tray
    /// keeps it, whatever the theme's.
    #[must_use]
    pub const fn with_own_icon(mut self, loaded: bool) -> Self {
        self.own_icon = loaded;
        self
    }

    /// `get_theme`: the desk's look, as pages last heard of it, else as it is now.
    pub(super) fn get_theme(&self) -> Result<ThemeState, RuntimeError> {
        let shown = lock(&self.appearance).shown.clone();
        shown.map_or_else(|| self.look_now().map(|(state, _)| state), Ok)
    }

    /// The desk's look now, and the frame of its windows in it.
    fn look_now(&self) -> Result<(ThemeState, Frame), RuntimeError> {
        let theme = self.theme.as_ref();
        let built_in = || RuntimeError::Theme("the built-in theme did not load".to_owned());
        let theme = theme.ok_or_else(built_in)?;
        let look = lock(&self.appearance).look.clone();
        let choice = self.mode_choice();
        let mode = qordia_theme::mode(choice, &look);
        let resolved = theme.resolve(mode, &look);
        let resolved = resolved.map_err(|error| RuntimeError::Theme(error.to_string()))?;
        let package = theme.package();
        let backdrop = qordia_theme::backdrop(package.backdrop(), &look);
        let state = ThemeState {
            mode: wire_mode(mode),
            choice,
            locked: self.mode_locked(),
            reduced_motion: look.reduced_motion,
            backdrop,
            tokens: tokens(&resolved)?,
            variables: resolved.variables(),
            theme: ThemeInfo {
                id: package.id().to_owned(),
                name: package.name().to_owned(),
                product_name: package.product().to_owned(),
                notification_sound: package
                    .assets()
                    .notification_sound
                    .as_ref()
                    .and_then(|file| self.ports.host.theme_file_url(file.as_str())),
            },
        };
        Ok((state, frame_of(mode, &resolved, backdrop)))
    }

    /// `set_theme_mode`, with `args`: the signed-in user's mode, on their other computers too.
    /// Picking the mode they have changes nothing, and policy may lock it.
    pub(super) fn set_theme_mode(&self, args: &Value) -> Result<(), RuntimeError> {
        #[derive(Deserialize)]
        struct ModeCall {
            mode: ModeChoice,
        }
        let ModeCall { mode } = read(args)?;
        if self.mode_locked() {
            return Err(RuntimeError::Locked(setting_id(DESK_ID, THEME_MODE)));
        }
        let at = self.mode_key(self.user()?)?;
        let value = Some(Value::from(mode.to_string()));
        if self.documents.setting(&at)? == value {
            return Ok(());
        }
        self.documents
            .set_setting(&at, value, self.ports.clock.now())?;
        self.theme_changed();
        Ok(())
    }

    /// Reads what the system asks for as the desk starts, so its first windows and pages get the
    /// look it shows. From then on, pages hear of the look when it changes.
    pub(super) fn start_theme(&self) {
        // A tick may look at the system meanwhile; its look comes after this one.
        let _turn = lock(&self.telling);
        let look = self.ports.appearance.look();
        lock(&self.appearance).look = look;
        let now = self.look_now();
        let now =
            now.inspect_err(|error| tracing::warn!(%error, "cannot resolve the desk's theme"));
        let (shown, frame) = now.ok().unzip();
        self.ports.host.set_frame(frame.unwrap_or_default());
        lock(&self.appearance).shown = shown;
        self.show_tray();
    }

    /// Looks at what the system asks for, and tells every page if the desk's look changes. Runs
    /// every tick.
    pub(super) fn check_appearance(&self) {
        let look = self.ports.appearance.look();
        {
            let mut appearance = lock(&self.appearance);
            if appearance.look == look {
                return;
            }
            tracing::info!(
                dark = look.dark,
                high_contrast = look.high_contrast,
                reduced_motion = look.reduced_motion,
                transparency = look.transparency,
                dark_taskbar = look.dark_taskbar,
                "the system's look changed"
            );
            appearance.look = look;
        }
        self.theme_changed();
    }

    /// Whether module windows are built see-through, for the theme's backdrop to show behind them.
    pub(super) fn translucent(&self) -> bool {
        let theme = self.theme.as_ref();
        theme.is_some_and(|theme| theme.package().backdrop() != Backdrop::None)
    }

    /// The desk's theme for the pages of a new window.
    pub(super) fn page_theme(&self) -> Option<PageTheme> {
        let variables = {
            let appearance = lock(&self.appearance);
            appearance.shown.as_ref()?.variables.clone()
        };
        let faces = self.theme.as_ref().map(ThemeStack::faces);
        let fonts = faces.unwrap_or_default().into_iter().map(|face| PageFont {
            family: face.family,
            file: face.font.file.as_str().to_owned(),
            weight: face.font.weight.clone(),
            italic: face.font.italic,
        });
        Some(PageTheme {
            variables,
            fonts: fonts.collect(),
        })
    }

    /// Tells every page the desk's look, if it is not what they last heard, and draws every
    /// window's frame in its mode and the tray's icon for the taskbar.
    pub(super) fn theme_changed(&self) {
        // Each event reads the look in its turn, so the last one has the look that stays.
        let _turn = lock(&self.telling);
        self.show_tray();
        let (state, frame) = match self.look_now() {
            Ok(look) => look,
            Err(error) => return tracing::warn!(%error, "cannot resolve the desk's theme"),
        };
        {
            let mut appearance = lock(&self.appearance);
            if appearance.shown.as_ref() == Some(&state) {
                return;
            }
            appearance.shown = Some(state.clone());
        }
        let event = Event::ThemeChanged(Box::new(ThemeChanged {
            type_: ThemeChangedType::ThemeChanged,
            theme: state,
        }));
        self.announce(&event, &self.audience(|_| true));
        self.ports.host.set_frame(frame);
    }

    /// Shows the theme's icon for the taskbar in the tray, if it is not the one there: the desk's
    /// own icon wins over the theme's, as under high contrast.
    fn show_tray(&self) {
        let Some(theme) = self.theme.as_ref() else {
            return;
        };
        if self.own_icon {
            return;
        }
        let file = {
            let appearance = lock(&self.appearance);
            let file = theme.package().assets().tray(&appearance.look);
            if appearance.tray.as_ref() == file {
                return;
            }
            file
        };
        tracing::debug!(icon = ?file, "the tray's icon changes");
        let png = file.and_then(|file| asset(theme, file));
        // What it shows, so a file that could not be read is read again at the next change.
        lock(&self.appearance).tray = png.as_ref().and(file.cloned());
        self.ports.host.set_tray_icon(png);
    }

    /// Whether machine policy locks the user's mode.
    fn mode_locked(&self) -> bool {
        self.modules.is_locked(&setting_id(DESK_ID, THEME_MODE))
    }

    /// The signed-in user's mode, unless policy locks it, else the team's, else the desk's.
    fn mode_choice(&self) -> ModeChoice {
        let user = self.user().ok();
        let kept = user.and_then(|user| self.documents.setting(&self.mode_key(user).ok()?).ok());
        let desk = self.manifest.theme().mode;
        let value = self.modules.own_setting(
            THEME_MODE,
            kept.flatten().as_ref(),
            &Value::from(desk.to_string()),
        );
        let chosen = value.and_then(|value| serde_json::from_value(value).ok());
        chosen.unwrap_or(desk)
    }

    /// Where `user`'s mode is kept.
    fn mode_key(&self, user: UserKey) -> Result<SettingKey, RuntimeError> {
        let desk = self.manifest.platform().id.clone();
        let module = desk_settings()?;
        Ok(SettingKey::new(
            desk,
            user,
            &module,
            THEME_MODE,
            SettingScope::User,
        )?)
    }
}

/// Whether a user's mode is kept at `at`.
pub(super) fn is_theme_mode(at: &SettingKey) -> bool {
    let SettingOf::Module { module, name } = at.of() else {
        return false;
    };
    name == THEME_MODE && desk_settings().is_ok_and(|key| key.as_str() == module)
}

/// The key the runtime's own settings are kept under.
fn desk_settings() -> Result<AppKey, CoreError> {
    AppKey::of(&AppId::parse(DESK_ID)?)
}

/// `mode` as pages get it.
const fn wire_mode(mode: Mode) -> ThemeMode {
    match mode {
        Mode::Light => ThemeMode::Light,
        Mode::Dark => ThemeMode::Dark,
        Mode::HighContrast => ThemeMode::HighContrast,
    }
}

/// The frame of the desk's windows in `mode`, coloured as `resolved`'s `chrome.titleBar.*`, with
/// `backdrop` behind module windows, but the system's under high contrast.
fn frame_of(mode: Mode, resolved: &Resolved, backdrop: Backdrop) -> Frame {
    let scheme = match mode {
        Mode::Light => Scheme::Light,
        Mode::Dark => Scheme::Dark,
        Mode::HighContrast => return Frame::default(),
    };
    Frame {
        scheme,
        colors: title_bar(resolved),
        backdrop,
    }
}

/// The colours of the title bars, as `resolved`'s `chrome.titleBar.*`.
fn title_bar(resolved: &Resolved) -> Option<FrameColors> {
    Some(FrameColors {
        background: resolved.srgb("chrome.titleBar.background")?,
        text: resolved.srgb("chrome.titleBar.text")?,
        border: resolved.srgb("chrome.titleBar.border")?,
    })
}

/// Every token of `resolved` as pages get it. A resolved theme fills the whole contract.
fn tokens(resolved: &Resolved) -> Result<ThemeTokens, RuntimeError> {
    let tokens = serde_json::to_value(resolved.tokens());
    let tokens = tokens.and_then(serde_json::from_value);
    tokens.map_err(|error| RuntimeError::Theme(error.to_string()))
}

/// The PNG image of `theme`'s app icon: `None` when it gives none, or it cannot be read.
#[must_use]
pub fn theme_app_icon(theme: &ThemeStack) -> Option<Vec<u8>> {
    asset(theme, theme.package().assets().app_icon.as_ref()?)
}

/// The bytes of `theme`'s asset `file`, or `None`, logged, when they cannot be read.
fn asset(theme: &ThemeStack, file: &ThemeFile) -> Option<Vec<u8>> {
    let read = theme.files()?.asset(file);
    read.inspect_err(|error| tracing::warn!(%error, %file, "cannot read the theme's asset"))
        .ok()
}
