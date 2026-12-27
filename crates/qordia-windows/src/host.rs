//! The `WindowHost` port and what flows across it.

use qordia_core::{InstanceId, Srgb8};
use qordia_types::placed_window_v1::PlacedWindow;
use qordia_types::theme_v1::Backdrop;

use crate::edge::Strip;
use crate::geometry::{Corner, Position, Size};
use crate::monitor::Monitor;
use crate::placement::Placement;
use crate::spec::WindowSpec;
use crate::text::{DeskText, Question, StoppedText};

/// The `WindowHost` port: creates, places and closes native windows. `qordia-adapter-tauri`
/// implements it, and `fakes::FakeWindowHost` records requests for tests.
///
/// Every method only makes a request. On Windows a webview cannot be built inside an event
/// handler without deadlocking, so the host acts later and reports what happened as a
/// [`HostEvent`], which the runtime passes to [`crate::WindowRegistry::apply`].
pub trait WindowHost: Send + Sync {
    /// Requests a window for `spec`. When this returns `Ok`, the host later reports
    /// [`HostEvent::Opened`] or [`HostEvent::OpenFailed`] for `spec.instance`, or only
    /// [`HostEvent::Closed`] when it closes first.
    ///
    /// # Errors
    ///
    /// [`HostError`] when the host cannot take the request. No event follows.
    fn open(&self, spec: WindowSpec) -> Result<(), HostError>;

    /// Requests that the window of `instance` close. The host reports
    /// [`HostEvent::Closed`] once it is gone.
    ///
    /// # Errors
    ///
    /// [`HostError`] when the host has no such window or cannot take the request.
    fn close(&self, instance: &InstanceId) -> Result<(), HostError>;

    /// Requests that the window of `instance` move its top left corner to `spot`. The host
    /// reports [`HostEvent::Moved`] once it has.
    ///
    /// # Errors
    ///
    /// As [`Self::close`].
    fn move_to(&self, instance: &InstanceId, spot: Spot) -> Result<(), HostError>;

    /// Requests that the content of the window of `instance` become `size`. The host reports
    /// [`HostEvent::Resized`] once it has.
    ///
    /// # Errors
    ///
    /// As [`Self::close`].
    fn resize(&self, instance: &InstanceId, size: Size) -> Result<(), HostError>;

    /// Requests that the window of `instance`, a module's, move and its content change size as `placement`
    /// says, as one change, and that only its parts show from then on, until its size changes any other
    /// way: all of it if there are none. A host that waits holds a still picture of what stays in place until
    /// the page has drawn at its new size ([`Self::settled`]), or for a moment if it never says so.
    ///
    /// # Errors
    ///
    /// As [`Self::close`].
    fn place(
        &self,
        instance: &InstanceId,
        placement: &Placement,
    ) -> Result<PlacedWindow, HostError> {
        self.move_to(instance, Spot::Position(placement.at))?;
        self.resize(instance, placement.size)?;
        Ok(PlacedWindow {
            cut: false,
            waits: false,
        })
    }

    /// Notes that the page of `instance` has drawn at the size that [`Self::place`] gave its window.
    ///
    /// # Errors
    ///
    /// As [`Self::close`].
    fn settled(&self, _instance: &InstanceId) -> Result<(), HostError> {
        Ok(())
    }

    /// Requests that the window of `instance` come to the front with the keyboard. The host
    /// reports [`HostEvent::Focused`] once it has.
    ///
    /// # Errors
    ///
    /// As [`Self::close`].
    fn focus(&self, instance: &InstanceId) -> Result<(), HostError>;

    /// Requests that the window of `instance` show, leaving the keyboard where it is where the
    /// system allows, or hide. Hiding does not close it.
    ///
    /// # Errors
    ///
    /// As [`Self::close`].
    fn show(&self, instance: &InstanceId, shown: bool) -> Result<(), HostError>;

    /// Requests that the window of `instance` load its page again, as when the user reloads it.
    ///
    /// # Errors
    ///
    /// As [`Self::close`].
    fn reload(&self, instance: &InstanceId) -> Result<(), HostError>;

    /// Requests that the window of `spec.instance`, which is open, be made again as `spec`, as its
    /// webview is of no more use. It opens on the page of `spec`, or with `stopped` on one that
    /// says so and links to it. The host reports nothing of the window that goes, and
    /// [`HostEvent::Rebuilt`] once the new one is there, or [`HostEvent::Closed`] if it cannot
    /// make it.
    ///
    /// # Errors
    ///
    /// As [`Self::close`].
    fn rebuild(&self, spec: WindowSpec, stopped: Option<StoppedText>) -> Result<(), HostError>;

    /// Requests that the user be asked `question` about the window of `instance`. The host reports
    /// [`HostEvent::Answered`] once they have answered, or have closed the window.
    ///
    /// # Errors
    ///
    /// As [`Self::close`].
    fn ask(&self, instance: &InstanceId, question: Question) -> Result<(), HostError>;

    /// Requests that the window of `instance` be titled `title`.
    ///
    /// # Errors
    ///
    /// As [`Self::close`].
    fn retitle(&self, instance: &InstanceId, title: &str) -> Result<(), HostError>;

    /// Requests that the window of `instance`, an app's, look as `look` says. It ends as asked last,
    /// and waits on no thread of the caller's.
    ///
    /// # Errors
    ///
    /// As [`Self::close`].
    fn dress(&self, instance: &InstanceId, look: WindowLook) -> Result<(), HostError>;

    /// Requests that the window of `instance` keep `strip` and go there, or on `None` give its
    /// strip back. The window ends as asked last. It waits on no thread of the caller's, though
    /// on the window's own thread it may do the work at once. A later [`Self::monitors`] sees the
    /// work area the strip leaves. A host that keeps no strips changes nothing.
    ///
    /// # Errors
    ///
    /// As [`Self::close`].
    fn reserve(&self, instance: &InstanceId, strip: Option<Strip>) -> Result<(), HostError>;

    /// Whether the system keeps the windows whose [`Protection`] blocks it out of captures. Where it
    /// cannot, they open all the same, and the desk records it.
    fn blocks_capture(&self) -> bool;

    /// Whether the host keeps strips along the edges of the screen at all.
    fn keeps_edges(&self) -> bool;

    /// The monitors, with the primary one first. Empty when they are not known.
    fn monitors(&self) -> Vec<Monitor>;

    /// Shows or hides every app window, those that open from now on too.
    fn show_apps(&self, shown: bool);

    /// Shows the sign-in page, with the session as it is now, or closes it.
    fn show_sign_in(&self, shown: bool);

    /// Brings the sign-in page to the front as it is, so a sign-in under way goes on, or opens it.
    fn raise_sign_in(&self);

    /// Shows the splash the desk shows while it starts, or closes it.
    fn show_splash(&self, shown: bool);

    /// Draws the title bar and border of every window of the desk, and of every window it opens
    /// from now on, as `frame`, and its backdrop behind module windows. On some systems its
    /// scheme also tells their pages which colour scheme to prefer.
    fn set_frame(&self, frame: Frame);

    /// Shows the PNG image `png` as the desk's tray icon, or its windows' icon with `None`.
    fn set_tray_icon(&self, png: Option<Vec<u8>>);

    /// Shows `text` in the desk's tray and About page.
    fn set_text(&self, text: DeskText);

    /// The address the desk's pages load the theme's file `file`, such as `assets/chime.wav`,
    /// from. `None` when the host cannot give one.
    fn theme_file_url(&self, file: &str) -> Option<String>;

    /// Ends the desk.
    fn quit(&self);
}

/// Where a window goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// Where an app says.
    Position(Position),
    /// Where it was before, exactly.
    Corner(Corner),
}

/// What the host reports about a window it was asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostEvent {
    /// The window exists and its page is loading.
    Opened {
        /// Its instance.
        instance: InstanceId,
        /// Where it opened.
        state: WindowState,
    },
    /// The window could not be created.
    OpenFailed {
        /// The instance that will not open.
        instance: InstanceId,
        /// Why.
        reason: HostError,
    },
    /// The window moved.
    Moved {
        /// Its instance.
        instance: InstanceId,
        /// Where its top left corner is now.
        corner: Corner,
    },
    /// The window changed size, as when it was maximised or restored.
    Resized {
        /// Its instance.
        instance: InstanceId,
        /// The size of its content now.
        size: Size,
        /// Whether it is maximised now.
        maximised: bool,
    },
    /// The window gained or lost the keyboard.
    Focused {
        /// Its instance.
        instance: InstanceId,
        /// Whether it has the keyboard now.
        focused: bool,
    },
    /// The window is gone: closed by the user, by the app, or on request.
    Closed(InstanceId),
    /// The user closed a module's window, which the host kept open.
    CloseRequested(InstanceId),
    /// The window's page failed. The window is still there.
    PageFailed {
        /// Its instance.
        instance: InstanceId,
        /// How.
        how: PageFailure,
    },
    /// The window was made again, as the runtime asked.
    Rebuilt(InstanceId),
    /// The user answered the question about the window.
    Answered {
        /// Its instance.
        instance: InstanceId,
        /// Whether they said yes.
        yes: bool,
    },
    /// The user picked a channel in the window's [`ChannelMenu`].
    ChannelPicked {
        /// Its instance.
        instance: InstanceId,
        /// The user channel, or `None` to be on none.
        channel: Option<String>,
    },
}

/// What tells an app's window from the desk's others.
#[derive(Clone, Debug, PartialEq, Eq)]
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

/// How a page failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageFailure {
    /// The process that ran it ended.
    Ended,
    /// It does not answer the user.
    Hung,
    /// The browser process ended, which every webview of the desk needs.
    BrowserEnded,
}

impl HostEvent {
    /// The instance the report is about.
    #[must_use]
    pub const fn instance(&self) -> &InstanceId {
        match self {
            Self::Opened { instance, .. }
            | Self::OpenFailed { instance, .. }
            | Self::Moved { instance, .. }
            | Self::Resized { instance, .. }
            | Self::Focused { instance, .. }
            | Self::Closed(instance)
            | Self::CloseRequested(instance)
            | Self::PageFailed { instance, .. }
            | Self::Rebuilt(instance)
            | Self::Answered { instance, .. }
            | Self::ChannelPicked { instance, .. } => instance,
        }
    }
}

/// Where an open window is, and whether it is maximised and has the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowState {
    /// Its top left corner.
    pub corner: Corner,
    /// The size of its content.
    pub size: Size,
    /// Whether it is maximised.
    pub maximised: bool,
    /// Whether it has the keyboard.
    pub focused: bool,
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

/// Why the host could not do what it was asked.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum HostError {
    /// The host has no window for the instance.
    #[error("the host has no window for instance {0}")]
    NoSuchWindow(InstanceId),
    /// The native window system failed.
    #[error("the window host failed: {0}")]
    Failed(String),
}
