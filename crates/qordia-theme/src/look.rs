//! What the operating system asks apps to look like, and the mode the desk shows.

pub use qordia_types::manifest_v1::ModeChoice;

use qordia_core::Srgb8;
use qordia_types::theme_v1::Backdrop;

/// The mode the desk shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Mode {
    /// Light.
    Light,
    /// Dark.
    Dark,
    /// The system's high contrast: the theme's high-contrast tokens, and every colour of the
    /// contract a CSS system colour where the system forces its colours.
    HighContrast,
}

impl Mode {
    /// Every mode.
    pub const ALL: [Self; 3] = [Self::Light, Self::Dark, Self::HighContrast];

    /// Its name, as the IPC messages and the resolver's `mode` contexts give it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::HighContrast => "high-contrast",
        }
    }

    /// The mode named `name`.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.name() == name)
    }
}

/// What the operating system asks apps to look like now.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a setting of its own in the system"
)]
pub struct SystemLook {
    /// Dark rather than light.
    pub dark: bool,
    /// High contrast, in which the system gives pages its colours, as Windows does.
    pub high_contrast: bool,
    /// More contrast in the theme's own colours, as macOS asks with "Increase contrast", which
    /// forces no colours on pages.
    pub more_contrast: bool,
    /// The user's accent colour and its shades, the accent first, where the system has one.
    pub accent: Vec<Srgb8>,
    /// Less motion.
    pub reduced_motion: bool,
    /// Whether windows may show the system's translucent backdrops.
    pub transparency: bool,
    /// Whether the taskbar, which holds the tray, is dark.
    pub dark_taskbar: bool,
}

impl SystemLook {
    /// The look for `choice`: under more contrast, which keeps the theme's own colours, light or
    /// dark as `choice` says, as without it. The system's dark mode stays for anything else.
    #[must_use]
    pub fn chosen(&self, choice: ModeChoice) -> Self {
        let dark = match choice {
            _ if !self.more_contrast || self.high_contrast => self.dark,
            ModeChoice::System => self.dark,
            ModeChoice::Light => false,
            ModeChoice::Dark => true,
        };
        Self {
            dark,
            ..self.clone()
        }
    }
}

/// The mode shown: high contrast whenever the system asks for it, or for more contrast, else
/// `choice`, with [`ModeChoice::System`] following the system.
#[must_use]
pub const fn mode(choice: ModeChoice, look: &SystemLook) -> Mode {
    match (look.high_contrast || look.more_contrast, choice, look.dark) {
        (true, _, _) => Mode::HighContrast,
        (false, ModeChoice::Light, _) | (false, ModeChoice::System, false) => Mode::Light,
        (false, ModeChoice::Dark, _) | (false, ModeChoice::System, true) => Mode::Dark,
    }
}

/// What module windows show behind their pages: the theme's `chosen` backdrop, unless the
/// system shows none or asks for high or more contrast.
#[must_use]
pub const fn backdrop(chosen: Backdrop, look: &SystemLook) -> Backdrop {
    if look.transparency && !look.high_contrast && !look.more_contrast {
        chosen
    } else {
        Backdrop::None
    }
}

/// How the operating system asks apps to look. Port.
pub trait SystemAppearance: Send + Sync {
    /// What it asks for now.
    fn look(&self) -> SystemLook;
}

#[cfg(test)]
mod tests;
