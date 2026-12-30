//! The window registry, and where windows are, behind the `WindowHost` port.
//!
//! Domain crate: pure Rust with no Tauri, no I/O and no async runtime. The registry is a
//! state machine driven by what the host reports; [`WindowHost`] is how the runtime asks
//! for windows.
#![forbid(unsafe_code)]

mod approving;
mod arrangement;
mod axis;
mod edge;
mod event;
mod geometry;
mod held;
mod host;
mod look;
mod monitor;
mod placement;
mod protection;
mod registry;
mod snapping;
mod spec;
mod tabbing;
mod text;
mod together;

#[cfg(any(test, feature = "fakes"))]
pub mod fakes;

use qordia_core::{Classify, CoreError, ErrorCode, InstanceId};

pub use approving::{ApprovalText, Approver, Clicks, Written};
pub use arrangement::{Arrangement, Places, Tabs};
pub use edge::{Strip, along};
pub use event::{DragEnd, HostEvent, MenuPick, PageFailure, PageTitle, WindowState};
pub use geometry::{Corner, Position, Size};
pub use held::Held;
pub use host::{HostError, Spot, TitleButton, WindowHost};
pub use look::{ChannelIcon, ChannelMenu, Frame, FrameColors, Scheme, WindowLook};
pub use monitor::{Area, Monitor, bring_back, fitted, locate, own_place, restore, stays};
pub use placement::{Part, Placement};
pub use protection::Protection;
pub use registry::{Change, Window, WindowRegistry};
pub use snapping::{Piece, Side, SnapMenu, Snapping, close_up};
pub use spec::{Content, Keyboard, Kind, PageFont, PageTheme, Storage, Style, WindowSpec};
pub use tabbing::{Out, TabAsk, TabLook, TabText, Tabbing};
pub use text::{AgentAction, AgentText, AgentsText, DeskText, Question, StoppedText};
pub use together::{Saved, gather, move_together, restore_together, snap_to};

/// Errors from the window registry and window geometry.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum WindowError {
    /// A cap from `qordia_core::Limit` was hit.
    #[error(transparent)]
    Core(#[from] CoreError),
    /// The id source repeated an instance id that is still in use.
    #[error("instance {0} is already in use")]
    DuplicateInstance(InstanceId),
    /// No window is opening or open for the instance.
    #[error("no window is open for instance {0}")]
    UnknownInstance(InstanceId),
    /// The window is still opening.
    #[error("instance {0} is still opening")]
    StillOpening(InstanceId),
    /// The window is hidden, and what was asked is only for one that shows.
    #[error("the window of instance {0} is hidden, and has to show first")]
    Hidden(InstanceId),
    /// The host reported that an open window opened again or failed to open.
    #[error("instance {0} is already open")]
    IllegalTransition(InstanceId),
    /// A window size outside [`Size::min`] of its window's kind and [`Size::MAX`].
    #[error(
        "window size {width}x{height} is outside {}x{} to {}x{}",
        .min.width(), .min.height(), Size::MAX.width(), Size::MAX.height()
    )]
    SizeOutOfRange {
        /// The requested width.
        width: i64,
        /// The requested height.
        height: i64,
        /// The smallest size for the window's kind.
        min: Size,
    },
    /// A part of a window that is empty, or larger than [`Size::MAX`].
    #[error(
        "a part of a window {width}x{height} large is outside 1x1 to {}x{}",
        Size::MAX.width(), Size::MAX.height()
    )]
    PartOutOfRange {
        /// The requested width.
        width: i64,
        /// The requested height.
        height: i64,
    },
    /// A strip along an edge of the screen deeper than [`Strip::MAX_THICKNESS`].
    #[error("a strip {0} pixels deep is deeper than {max}", max = Strip::MAX_THICKNESS)]
    ThicknessOutOfRange(u64),
    /// A window position no desktop has.
    #[error("window position {x},{y} is too far from the desktop")]
    PositionOutOfRange {
        /// The requested left edge.
        x: i64,
        /// The requested top edge.
        y: i64,
    },
}

impl Classify for WindowError {
    fn code(&self) -> ErrorCode {
        match self {
            Self::Core(error) => error.code(),
            Self::DuplicateInstance(_) | Self::IllegalTransition(_) => ErrorCode::Internal,
            Self::UnknownInstance(_) => ErrorCode::NotFound,
            Self::StillOpening(_) | Self::Hidden(_) => ErrorCode::Conflict,
            Self::SizeOutOfRange { .. }
            | Self::PartOutOfRange { .. }
            | Self::PositionOutOfRange { .. }
            | Self::ThicknessOutOfRange(_) => ErrorCode::InvalidInput,
        }
    }
}
