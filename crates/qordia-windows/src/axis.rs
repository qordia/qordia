//! The two axes of the desktop, along which windows are measured one at a time.

use crate::geometry::pixel;
use crate::monitor::Area;

/// Where something starts and ends along an axis.
pub(crate) type Span = (i64, i64);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Axis {
    Across,
    Down,
}

pub(crate) const AXES: [Axis; 2] = [Axis::Across, Axis::Down];

impl Axis {
    pub(crate) const fn other(self) -> Self {
        match self {
            Self::Across => Self::Down,
            Self::Down => Self::Across,
        }
    }

    pub(crate) fn span(self, area: Area) -> Span {
        let (start, length) = match self {
            Self::Across => (area.x, area.width),
            Self::Down => (area.y, area.height),
        };
        (i64::from(start), i64::from(start) + i64::from(length))
    }

    /// `area`, from `start` to `end` along this axis.
    pub(crate) fn with(self, area: Area, (start, end): Span) -> Area {
        let length = u32::try_from((end - start).max(0)).unwrap_or(u32::MAX);
        match self {
            Self::Across => Area {
                x: pixel(start),
                width: length,
                ..area
            },
            Self::Down => Area {
                y: pixel(start),
                height: length,
                ..area
            },
        }
    }

    /// How much of this axis `a` and `b` share. Less than nothing for a gap between them.
    pub(crate) fn shared(self, a: Area, b: Area) -> i64 {
        let ((a_start, a_end), (b_start, b_end)) = (self.span(a), self.span(b));
        a_end.min(b_end) - a_start.max(b_start)
    }
}
