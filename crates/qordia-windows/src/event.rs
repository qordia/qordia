//! What the host reports of windows.

use qordia_core::InstanceId;
use qordia_types::windows_v1 as wire;

use crate::geometry::{Corner, Size};
use crate::host::HostError;
use crate::monitor::{Area, pixels};
use crate::snapping::{Piece, Side};
use crate::spec::Kind;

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
    /// The window shows here, and may have moved, changed size, or been maximised or restored.
    Placed {
        /// Its instance.
        instance: InstanceId,
        /// Where its top left corner is now.
        corner: Corner,
        /// The size of its content now.
        size: Size,
        /// Whether it is maximised now, or full screen, as when its page plays a video so.
        maximised: bool,
        /// What the user sees of it now.
        seen: Area,
    },
    /// The user or an app minimised the window. The next [`Self::Placed`] says that it is back.
    Minimised(InstanceId),
    /// The user took hold of the window, or of its edge, to drag it.
    DragBegan(InstanceId),
    /// The drag of the window is over, also if the window has gone. The host has reported where it is,
    /// and the others of its group.
    DragEnded {
        /// Its instance.
        instance: InstanceId,
        /// How.
        end: DragEnd,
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
    /// The user picked something of the desk's in the window's system menu.
    Picked {
        /// Its instance.
        instance: InstanceId,
        /// What.
        what: MenuPick,
    },
}

/// What a user picks in the system menu of a window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuPick {
    /// In its [`crate::ChannelMenu`], a user channel, or `None` to be on none.
    Channel(Option<String>),
    /// In its [`crate::SnapMenu`], that it goes to another window.
    SnapTo {
        /// The instance of that one.
        to: InstanceId,
        /// The side of it.
        side: Side,
    },
    /// There, that it leaves its group.
    LeaveGroup,
}

/// How the user ended a drag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DragEnd {
    /// They let go of the window, which may join those of `shown`: the windows of apps they saw.
    LetGo {
        /// Their instances.
        shown: Vec<InstanceId>,
        /// The window of its group, or it, whose monitor's scale they all have.
        scaled: InstanceId,
    },
    /// They let go of it while they held the key that takes a window out of its group.
    Freed,
    /// They took it back or never moved it, the system snapped or maximised the window for it, or the
    /// window has gone.
    Nothing,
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
            | Self::Placed { instance, .. }
            | Self::Focused { instance, .. }
            | Self::DragEnded { instance, .. }
            | Self::DragBegan(instance)
            | Self::Minimised(instance)
            | Self::Closed(instance)
            | Self::CloseRequested(instance)
            | Self::PageFailed { instance, .. }
            | Self::Rebuilt(instance)
            | Self::Answered { instance, .. }
            | Self::Picked { instance, .. } => instance,
        }
    }
}

/// Where an open window is, and whether it is minimised or maximised and has the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowState {
    /// Its top left corner.
    pub corner: Corner,
    /// The size of its content.
    pub size: Size,
    /// What the user sees of it, without the invisible border that a system may put around it.
    pub seen: Area,
    /// Whether it is minimised. The rest is then as it was before.
    pub minimised: bool,
    /// Whether it is maximised, or full screen.
    pub maximised: bool,
    /// Whether it has the keyboard.
    pub focused: bool,
}

impl WindowState {
    /// Whether it is not at its own place, as it is minimised or maximised.
    #[must_use]
    pub const fn is_away(&self) -> bool {
        self.minimised || self.maximised
    }

    /// Whether it is minimised or maximised, for apps.
    #[must_use]
    pub const fn for_apps(&self) -> wire::WindowState {
        match self {
            Self {
                minimised: true, ..
            } => wire::WindowState::Minimized,
            Self {
                maximised: true, ..
            } => wire::WindowState::Maximized,
            _ => wire::WindowState::Normal,
        }
    }

    /// It as one of a group, if it can change size or is `fixed`.
    #[must_use]
    pub fn piece(&self, fixed: bool) -> Piece {
        let pixels = |length: u32| pixels(length, self.corner.dpi);
        let (now, min) = (self.size, Size::min(Kind::App));
        // What it can lose is content, and not its frame.
        let least = |seen: u32, now: u32, min: u32| {
            seen.saturating_sub(pixels(now)).saturating_add(pixels(min))
        };
        Piece {
            seen: self.seen,
            least: (
                least(self.seen.width, now.width(), min.width()),
                least(self.seen.height, now.height(), min.height()),
            ),
            fixed,
        }
    }
}
