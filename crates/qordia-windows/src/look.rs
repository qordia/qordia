//! How the desk's windows look.

use qordia_core::Srgb8;
use qordia_types::theme_v1::Backdrop;

use crate::tabbing::TabLook;

/// What tells an app's window from the desk's others.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowLook {
    /// Its title.
    pub title: String,
    /// Whether an agent changed it, so its title bar has the frame's colours for agents.
    pub by_agent: bool,
    /// The icon before its title, in place of the desk's, where title bars have one.
    pub icon: Option<ChannelIcon>,
    /// The colour of its border, in place of the frame's, where the frame has colours at all.
    pub border: Option<Srgb8>,
    /// The menu its user changes its user channel in, where windows have a menu of the system's.
    pub menu: Option<ChannelMenu>,
    /// How its tab looks, where it shares a frame.
    pub tab: TabLook,
}

/// The icon of a user channel: its number on its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChannelIcon {
    /// The channel's colour.
    pub color: Srgb8,
    /// Its number, from `1` to `8`.
    pub glyph: char,
}

/// The menu of user channels that a window's system menu has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelMenu {
    /// What the system menu calls it, with `&` before the letter that picks it.
    pub title: String,
    /// Its items: the user channel each puts the window on, or `None` to take it off, and what it
    /// says.
    pub channels: Vec<(Option<String>, String)>,
    /// The channel the window is on.
    pub current: Option<String>,
}

/// How the title bars and borders of the desk's windows look, which follow the look it shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    /// The colour scheme they are drawn in.
    pub scheme: Scheme,
    /// Their colours, where the system lets the desk choose them; `None` leaves them to it, as
    /// under high contrast. A module window's title bar shows its backdrop instead, if any.
    pub colors: Option<FrameColors>,
    /// Those of a window that an agent changed ([`WindowLook::by_agent`]), in the same way.
    pub agent_colors: Option<FrameColors>,
    /// What module windows show behind their pages and title bars.
    pub backdrop: Backdrop,
}

/// The colour scheme of the desk's windows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scheme {
    /// The system's, as under high contrast.
    #[default]
    System,
    /// Light.
    Light,
    /// Dark.
    Dark,
}

/// The colours of a title bar and the border around its window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameColors {
    /// The title bar's background.
    pub background: Srgb8,
    /// Its text.
    pub text: Srgb8,
    /// The border.
    pub border: Srgb8,
}
