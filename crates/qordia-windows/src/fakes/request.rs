//! What the fake window host is asked for, and what a window system reports of it.

use qordia_core::InstanceId;

use crate::edge::Strip;
use crate::event::{HostEvent, WindowState};
use crate::geometry::{Corner, Position, Size};
use crate::host::Spot;
use crate::monitor::Area;
use crate::spec::{Keyboard, Kind, WindowSpec};
use crate::text::{Question, StoppedText};

/// A request the fake host received.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    /// `WindowHost::open`.
    Open(Box<WindowSpec>),
    /// `WindowHost::close`.
    Close(InstanceId),
    /// `WindowHost::move_to`.
    Move(InstanceId, Spot),
    /// `WindowHost::resize`.
    Resize(InstanceId, Size),
    /// `WindowHost::focus`.
    Focus(InstanceId),
    /// `WindowHost::show`.
    Show(InstanceId, bool),
    /// `WindowHost::reload`.
    Reload(InstanceId),
    /// `WindowHost::rebuild`.
    Rebuild(Box<WindowSpec>, Option<StoppedText>),
    /// `WindowHost::ask`.
    Ask(InstanceId, Question),
    /// `WindowHost::retitle`.
    Retitle(InstanceId, String),
    /// `WindowHost::reserve`.
    Reserve(InstanceId, Option<Strip>),
    /// `WindowHost::lay_out`.
    LayOut(Vec<(InstanceId, Area)>),
    /// `WindowHost::show_apps`.
    ShowApps(bool),
    /// `WindowHost::show_sign_in`.
    ShowSignIn(bool),
    /// `WindowHost::raise_sign_in`.
    RaiseSignIn,
    /// `WindowHost::quit`.
    Quit,
}

impl Request {
    /// What a window system reports once it has done what this asks of a window. One that opens
    /// without a spot goes to the top left, and one that opens maximised as [`maximised`] says.
    #[must_use]
    pub fn report(&self) -> Option<HostEvent> {
        Some(match self.clone() {
            Self::Open(spec) => {
                let spot = spec.spot.unwrap_or(Spot::Position(Position { x: 0, y: 0 }));
                let (corner, size) = if spec.maximised {
                    maximised()
                } else {
                    (corner(spot), spec.size)
                };
                let state = WindowState {
                    corner,
                    size,
                    seen: Area::of(corner, size),
                    minimised: false,
                    maximised: spec.maximised,
                    focused: spec.keyboard == Keyboard::AtOnce,
                };
                let instance = spec.instance;
                HostEvent::Opened { instance, state }
            }
            Self::Rebuild(spec, _) => HostEvent::Rebuilt(spec.instance),
            Self::Close(instance) => HostEvent::Closed(instance),
            Self::Move(instance, spot) => moved(&instance, corner(spot)),
            Self::Resize(instance, size) => HostEvent::Resized {
                instance,
                size,
                maximised: false,
                seen: Area::of(
                    Corner {
                        x: 0,
                        y: 0,
                        dpi: 96,
                    },
                    size,
                ),
            },
            Self::Focus(instance) => HostEvent::Focused {
                instance,
                focused: true,
            },
            Self::Show(..)
            | Self::Reload(_)
            | Self::Ask(..)
            | Self::Retitle(..)
            | Self::Reserve(..)
            | Self::LayOut(_)
            | Self::ShowApps(_)
            | Self::ShowSignIn(_)
            | Self::RaiseSignIn
            | Self::Quit => return None,
        })
    }
}

/// Where a window is that is maximised on [`monitor`].
#[must_use]
pub fn maximised() -> (Corner, Size) {
    let corner = Corner {
        x: -8,
        y: -8,
        dpi: 96,
    };
    (corner, Size::nearest(Kind::App, 1920, 1050))
}

/// Where a window is that went to `spot` on a monitor without scaling.
fn corner(spot: Spot) -> Corner {
    match spot {
        Spot::Position(Position { x, y }) => Corner { x, y, dpi: 96 },
        Spot::Corner(corner) => corner,
    }
}

/// The report that the window of `instance` went to `corner`, at the size windows have by default.
#[must_use]
pub fn moved(instance: &InstanceId, corner: Corner) -> HostEvent {
    HostEvent::Moved {
        instance: instance.clone(),
        corner,
        seen: Area::of(corner, Size::DEFAULT),
    }
}
