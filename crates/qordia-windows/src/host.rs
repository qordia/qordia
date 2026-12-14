//! The `WindowHost` port and what flows across it.

use std::collections::BTreeMap;

use qordia_core::{AppId, AppKey, InstanceId, Srgb8};
use qordia_types::theme_v1::Backdrop;
use url::Url;

use crate::edge::Strip;
use crate::geometry::{Corner, Position, Size};
use crate::monitor::Monitor;
use crate::protection::Protection;
use crate::text::DeskText;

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

    /// Requests that the window of `instance` be titled `title`.
    ///
    /// # Errors
    ///
    /// As [`Self::close`].
    fn retitle(&self, instance: &InstanceId, title: &str) -> Result<(), HostError>;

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
            | Self::CloseRequested(instance) => instance,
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

/// Everything the host needs to open one window of an app or a module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowSpec {
    /// Whose window it is.
    pub kind: Kind,
    /// The app, as the manifest names it, or the module, by the id FDC3 knows it by.
    pub app: AppId,
    /// The new instance. The host derives the window's label from it, `kind` and `key`.
    pub instance: InstanceId,
    /// The key of the app or module, which ties the window to its capability and origin.
    pub key: AppKey,
    /// Window title.
    pub title: String,
    /// What the window shows.
    pub content: Content,
    /// Where its pages keep their cookies and storage.
    pub storage: Storage,
    /// What the user may take out of it.
    pub protection: Protection,
    /// What the system's clipboard holds in place of a copy that stays in the desk, if the user may
    /// paste any such copy in it.
    pub copy_notice: Option<String>,
    /// Where its top left corner goes, or `None` to leave it to the window system.
    pub spot: Option<Spot>,
    /// Initial size.
    pub size: Size,
    /// Whether the user can resize the window.
    pub resizable: bool,
    /// Whether it takes the keyboard when the user clicks it.
    pub focusable: bool,
    /// How it looks.
    pub style: Style,
    /// The desk's theme for its pages, or `None` when they get none.
    pub theme: Option<PageTheme>,
    /// Whether it is built see-through where the system can draw a backdrop, for the frame's to
    /// show behind its page. Only a module's window may be.
    pub translucent: bool,
}

/// Where the pages of a window keep their cookies and storage.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Storage {
    /// The session they share with the other apps that name it, or `None` for what only the windows
    /// of their own app or module share.
    pub session: Option<String>,
    /// Whether it stays off the disk, and is forgotten with the last window that shares it.
    pub private: bool,
}

/// The desk's theme, as a window's pages get it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageTheme {
    /// Each token's CSS value by its custom property, such as `--q-color-text`.
    pub variables: BTreeMap<String, String>,
    /// The theme's fonts, which pages load from the host.
    pub fonts: Vec<PageFont>,
}

/// One of the theme's fonts, as a page loads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageFont {
    /// The family pages know it by.
    pub family: String,
    /// Its file in the theme, such as `assets/acme-sans.woff2`, which the host serves.
    pub file: String,
    /// The weights it holds, such as `400` or `400 700`.
    pub weight: String,
    /// Whether it is italic.
    pub italic: bool,
}

/// How the title bars and borders of the desk's windows look, which follow the look it shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    /// The colour scheme they are drawn in.
    pub scheme: Scheme,
    /// Their colours, where the system lets the desk choose them; `None` leaves them to it, as
    /// under high contrast. A module window's title bar shows its backdrop instead, if any.
    pub colors: Option<FrameColors>,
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

/// Whose a window is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// An app's. It shows as it opens, unless the desk's apps are hidden.
    App,
    /// A module's. It starts hidden, and shows when its module asks. When the user closes it,
    /// the host keeps it open and reports [`HostEvent::CloseRequested`].
    Module,
}

/// How a window looks, beyond its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    /// Whether it has the system's title bar and border.
    pub frame: bool,
    /// Whether it stays above other windows.
    pub always_on_top: bool,
    /// Whether it shows in the taskbar.
    pub taskbar: bool,
}

impl Style {
    /// An ordinary window: framed, in the taskbar, not kept on top.
    pub const NORMAL: Self = Self {
        frame: true,
        always_on_top: false,
        taskbar: true,
    };
}

/// What an app window shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Content {
    /// A page on the network: a remote site, or a dev server on localhost.
    Remote(Url),
    /// A page of the app's static bundle, which the host serves under the app's own origin.
    Bundle {
        /// The entry's path in the bundle, with any query and fragment, such as `/index.html`.
        path: String,
    },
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
