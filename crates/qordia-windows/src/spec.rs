//! What a window of an app or a module is, as the runtime asks the host for it.

use core::time::Duration;

use std::collections::BTreeMap;

use qordia_core::{AppId, AppKey, InstanceId};
use url::Url;

use crate::geometry::Size;
use crate::host::Spot;
use crate::protection::Protection;

/// Everything the host needs to open one window of an app or a module.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a thing of its own that a window is or is not"
)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowSpec {
    /// Whose window it is.
    pub kind: Kind,
    /// The app, as the manifest names it, or the module, by the id FDC3 knows it by.
    pub app: AppId,
    /// How long its requests may wait for the user's approval: none, unless it is one of the desk's
    /// agents.
    pub approval_wait: Duration,
    /// The new instance. The host derives the window's label from it, `kind` and `key`.
    pub instance: InstanceId,
    /// The key of the app or module, which ties the window to its capability and origin.
    pub key: AppKey,
    /// Window title.
    pub title: String,
    /// Whether the host reports the titles of its pages, with [`crate::HostEvent::Titled`].
    pub page_title: bool,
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
    /// Whether it opens maximised, and goes back to its spot and size from there.
    pub maximised: bool,
    /// Whether it opens hidden, as it is to be a tab of a frame.
    pub tab: bool,
    /// Whether the user can resize the window.
    pub resizable: bool,
    /// When it takes the keyboard.
    pub keyboard: Keyboard,
    /// How it looks.
    pub style: Style,
    /// The desk's theme for its pages, or `None` when they get none.
    pub theme: Option<PageTheme>,
    /// Whether it is built see-through where the system can draw a backdrop, for the frame's to
    /// show behind its page. Only a module's window may be.
    pub translucent: bool,
}

/// When a window takes the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keyboard {
    /// As it opens, and when the user goes to it.
    AtOnce,
    /// When the user goes to it.
    Later,
    /// Never, even when the user clicks it.
    Never,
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

/// Whose a window is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// An app's. It shows as it opens, unless the desk's apps are hidden.
    App,
    /// A module's. It starts hidden, and shows when its module asks. When the user closes it,
    /// the host keeps it open and reports [`crate::HostEvent::CloseRequested`].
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
