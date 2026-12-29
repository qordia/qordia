//! Where a module puts its window as one change, and the parts of it that show there.

use qordia_types::{monitor_v1::Rect, windows_v1 as wire};

use crate::geometry::{axis, physical};
use crate::{Area, Position, Size, WindowError};

/// A part of a module's window, which shows, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Part {
    /// Its top left corner, from the window's.
    pub corner: Position,
    /// How wide it is, from 1 to that of [`Size::MAX`].
    pub width: u32,
    /// How high it is, from 1 to that of [`Size::MAX`].
    pub height: u32,
}

impl TryFrom<Rect> for Part {
    type Error = WindowError;

    fn try_from(rect: Rect) -> Result<Self, WindowError> {
        let Rect {
            x,
            y,
            width,
            height,
        } = rect;
        let size = axis(width, 1, Size::MAX.width()).zip(axis(height, 1, Size::MAX.height()));
        let (width, height) = size.ok_or(WindowError::PartOutOfRange { width, height })?;
        Ok(Self {
            corner: wire::Position { x, y }.try_into()?,
            width,
            height,
        })
    }
}

/// Where a module's window goes, how large its content becomes, and what of it shows there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placement {
    /// Its top left corner.
    pub at: Position,
    /// The size of its content.
    pub size: Size,
    /// The parts of it that show, or none for all of it to show.
    pub parts: Vec<Part>,
}

impl Placement {
    /// What the window covers on a screen at `dpi`.
    #[must_use]
    pub fn area(&self, dpi: u32) -> Area {
        covered(self.at, (self.size.width(), self.size.height()), dpi)
    }

    /// What of the window shows on a screen at `dpi`, from its corner: one area as large as the window if
    /// all of it does. Each edge lies where a window with that edge has it, so the bar of a dock covers
    /// the same pixels alone and beside its menu.
    #[must_use]
    pub fn shown(&self, dpi: u32) -> Vec<Area> {
        let window = self.area(dpi);
        if self.parts.is_empty() {
            return vec![Area {
                x: 0,
                y: 0,
                ..window
            }];
        }
        let shown = |part: &Part| {
            let corner = Position {
                x: self.at.x.saturating_add(part.corner.x),
                y: self.at.y.saturating_add(part.corner.y),
            };
            let on_screen = covered(corner, (part.width, part.height), dpi);
            Area {
                x: on_screen.x.saturating_sub(window.x),
                y: on_screen.y.saturating_sub(window.y),
                ..on_screen
            }
        };
        self.parts.iter().map(shown).collect()
    }
}

/// What something at `at`, this wide and high, covers on a screen at `dpi`. Each edge is rounded for
/// itself, so two that share one share it on the screen too.
fn covered(at: Position, (width, height): (u32, u32), dpi: u32) -> Area {
    let (x, y) = (pixel(at.x, dpi), pixel(at.y, dpi));
    let right = pixel(at.x.saturating_add_unsigned(width), dpi);
    let bottom = pixel(at.y.saturating_add_unsigned(height), dpi);
    Area {
        x,
        y,
        width: right.abs_diff(x),
        height: bottom.abs_diff(y),
    }
}

/// The physical pixel of a screen at `dpi` where the logical one at `at` is. Halves go away from zero, as
/// the host's toolkit has them where it moves a window by itself, so the two agree left of the primary
/// monitor and above it too.
pub(crate) fn pixel(at: i32, dpi: u32) -> i32 {
    physical(i64::from(at).abs(), dpi).saturating_mul(at.signum())
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::{Kind, stays};

    /// The scales that Windows offers up to 225 %.
    const DPI: [u32; 6] = [96, 120, 144, 168, 192, 216];

    #[test]
    fn halves_go_away_from_zero() {
        let pixels = [-1001, -1, 0, 1, 1001].map(|at| pixel(at, 144));
        assert_eq!(pixels, [-1502, -2, 0, 2, 1502]);
    }

    #[test]
    fn a_window_with_no_parts_shows_whole() {
        let placement = Placement {
            at: Position { x: 100, y: 50 },
            size: Size::DEFAULT,
            parts: vec![],
        };
        let window = Area {
            x: 150,
            y: 75,
            width: 1536,
            height: 1152,
        };
        assert_eq!(placement.area(144), window);
        let whole = Area {
            x: 0,
            y: 0,
            ..window
        };
        assert_eq!(placement.shown(144), [whole]);
    }

    proptest! {
        /// A floating dock whose menu opens over it and to its left, so that its window's corner moves.
        #[test]
        fn a_dock_covers_the_same_pixels_alone_and_beside_its_menu(
            x in -5000..5000i32,
            y in -5000..5000i32,
            (wide, before, over) in (40..800u32, 4..800i32, 60..800i32),
            dpi in proptest::sample::select(&DPI[..]),
        ) {
            let bar = covered(Position { x, y }, (wide, 52), dpi);
            let (width, height) = (wide.saturating_add_signed(before), 52u32.saturating_add_signed(over));
            let menu = Part {
                corner: Position { x: 0, y: 0 },
                width,
                height: height - 60,
            };
            let part = Part {
                corner: Position { x: before, y: over },
                width: wide,
                height: 52,
            };
            let open = Placement {
                at: Position { x: x - before, y: y - over },
                size: Size::of(Kind::Module, width.into(), height.into()).unwrap(),
                parts: vec![part, menu],
            };
            let window = open.area(dpi);
            prop_assert_eq!(stays(bar, window), Some(bar));
            let shown = open.shown(dpi);
            let on_screen = Area { x: shown[0].x + window.x, y: shown[0].y + window.y, ..shown[0] };
            prop_assert_eq!(on_screen, bar);
            prop_assert_eq!((shown[1].x, shown[1].y), (0, 0));
        }
    }
}
