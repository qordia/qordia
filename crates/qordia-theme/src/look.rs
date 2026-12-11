//! What the operating system asks apps to look like, and the mode the desk shows.

use crate::color::Srgb8;

/// The mode the desk shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Mode {
    /// Light.
    Light,
    /// Dark.
    Dark,
    /// The system's high contrast: every colour of the contract is a CSS system colour.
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

/// The mode a user, a team or a desk chooses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ModeChoice {
    /// The system's mode.
    #[default]
    System,
    /// Light, whatever the system shows.
    Light,
    /// Dark, whatever the system shows.
    Dark,
}

impl ModeChoice {
    /// Every choice.
    pub const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    /// Its name, as settings and the manifest give it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    /// The choice named `name`.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|choice| choice.name() == name)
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
    /// High contrast.
    pub high_contrast: bool,
    /// The user's accent colour and its shades, the accent first, where the system has one.
    pub accent: Vec<Srgb8>,
    /// Less motion.
    pub reduced_motion: bool,
    /// Whether windows may be translucent.
    pub transparency: bool,
}

/// The mode shown: high contrast whenever the system asks for it, else `choice`, with
/// [`ModeChoice::System`] following the system.
#[must_use]
pub const fn mode(choice: ModeChoice, look: &SystemLook) -> Mode {
    match (look.high_contrast, choice, look.dark) {
        (true, _, _) => Mode::HighContrast,
        (false, ModeChoice::Light, _) | (false, ModeChoice::System, false) => Mode::Light,
        (false, ModeChoice::Dark, _) | (false, ModeChoice::System, true) => Mode::Dark,
    }
}

/// How the operating system asks apps to look. Port.
pub trait SystemAppearance: Send + Sync {
    /// What it asks for now.
    fn look(&self) -> SystemLook;
}

#[cfg(test)]
mod tests;
