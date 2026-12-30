//! What the host reports of windows.

use core::fmt;

use qordia_core::InstanceId;
use qordia_types::windows_v1 as wire;

use crate::geometry::{Corner, Size};
use crate::host::HostError;
use crate::monitor::{Area, length, pixels};
use crate::snapping::{Piece, Side};
use crate::spec::Kind;
use crate::tabbing::TabAsk;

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
        /// As [`WindowState::aside`].
        aside: bool,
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
    /// The page of a window whose spec has `page_title` has another title.
    Titled {
        /// Its instance.
        instance: InstanceId,
        /// As the page has it, or `None` if the page has none, or is not the app's own.
        title: Option<PageTitle>,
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
    /// The user asked something of the window, as a tab.
    TabAsked {
        /// Its instance.
        instance: InstanceId,
        /// What.
        what: TabAsk,
    },
    /// The host cannot show the window as a tab of the frame it shares.
    NotTab(InstanceId),
}

/// What a page calls itself.
#[derive(Clone, PartialEq, Eq)]
pub struct PageTitle(pub String);

/// Without the title, which may say who the user deals with, as logs show this.
impl fmt::Debug for PageTitle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PageTitle(..)")
    }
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
    /// They let go of it over the title bar of another window, or over the strip of tabs there: it and those
    /// that share its frame are to be tabs of that one.
    Onto {
        /// The other window.
        window: InstanceId,
        /// The place among its tabs, counted from zero. None if it has none yet.
        index: Option<usize>,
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
            | Self::Titled { instance, .. }
            | Self::Rebuilt(instance)
            | Self::NotTab(instance)
            | Self::TabAsked { instance, .. }
            | Self::Answered { instance, .. }
            | Self::Picked { instance, .. } => instance,
        }
    }
}

/// Where an open window is, and whether it is minimised or maximised and has the keyboard.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a thing of its own that the system says of a window"
)]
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
    /// Whether the system has it aside: snapped to a part of the screen, from where it gets its own size
    /// back as the user drags it, or on another virtual desktop. No app snaps it or moves its group then.
    pub aside: bool,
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
        let least = self.sized(Size::min(Kind::App)).seen;
        Piece {
            seen: self.seen,
            least: (least.width, least.height),
            fixed,
        }
    }

    /// It with content of `size`, in the frame it has.
    #[must_use]
    pub fn sized(&self, size: Size) -> Self {
        let (width, height) = self.frame();
        let seen =
            |content: u32, frame: u32| pixels(content, self.corner.dpi).saturating_add(frame);
        Self {
            size,
            seen: Area {
                width: seen(size.width(), width),
                height: seen(size.height(), height),
                ..self.seen
            },
            ..*self
        }
    }

    /// The top left corner, and the size of the content, of a window in a frame as it has, of which the
    /// user sees `area`.
    #[must_use]
    pub fn framed(&self, area: Area) -> (Corner, Size) {
        let (width, height) = self.frame();
        let content = |seen: u32, frame: u32| length(seen.saturating_sub(frame), self.corner.dpi);
        let size = Size::nearest(
            Kind::App,
            content(area.width, width),
            content(area.height, height),
        );
        let corner = Corner {
            x: area
                .x
                .saturating_sub(self.seen.x)
                .saturating_add(self.corner.x),
            y: area
                .y
                .saturating_sub(self.seen.y)
                .saturating_add(self.corner.y),
            ..self.corner
        };
        (corner, size)
    }

    /// How much wider and higher what the user sees of it is than its content.
    fn frame(&self) -> (u32, u32) {
        let around =
            |seen: u32, content: u32| seen.saturating_sub(pixels(content, self.corner.dpi));
        (
            around(self.seen.width, self.size.width()),
            around(self.seen.height, self.size.height()),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        /// Another window in the frame of one is framed as that one is, whatever its scale.
        #[test]
        fn a_window_is_framed_as_another(
            (x, y) in (-9_000..9_000, -9_000..9_000),
            (width, height) in (200_u32..4_000, 150_u32..4_000),
            (other_width, other_height) in (200_i64..4_000, 150_i64..4_000),
            (border, title) in (-20_i32..20, 0_u32..90),
            dpi in 96_u32..=384,
        ) {
            let state = WindowState {
                corner: Corner { x, y, dpi },
                size: Size::nearest(Kind::App, width, height),
                seen: Area {
                    x: x + border,
                    y,
                    width: pixels(width, dpi) + 2,
                    height: pixels(height, dpi) + title,
                },
                minimised: false,
                maximised: false,
                aside: false,
                focused: false,
            };
            prop_assert_eq!(state.framed(state.seen), (state.corner, state.size));
            let size = Size::new(other_width, other_height).unwrap();
            let other = state.sized(size);
            prop_assert_eq!(state.framed(other.seen), (state.corner, size));
            prop_assert_eq!(other.sized(state.size), state);
        }
    }
}
