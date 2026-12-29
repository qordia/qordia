//! Where windows meet as the user drags them, and how windows that belong together share their
//! edges. Pure maths on what the user sees of each window, in physical pixels.

use core::ops::RangeInclusive;

use qordia_types::windows_v1 as wire;

use crate::axis::{AXES, Axis};
use crate::geometry::{Corner, pixel, scaled};
use crate::monitor::Area;

/// How far apart two windows of a group may be and still touch, in physical pixels: as far as saving
/// them in logical ones puts them on a screen at 300%.
pub(crate) const SLACK: u32 = 3;

/// How windows snap together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapping {
    /// How near an edge meets another as the user drags it, in logical pixels.
    pub distance: u32,
    /// What does it without dragging.
    pub menu: SnapMenu,
}

impl Snapping {
    /// The distances there are to choose from.
    pub const DISTANCES: RangeInclusive<i64> = 4..=48;
    /// The distance of a desk that names none.
    pub const DISTANCE: i64 = 12;
}

/// What the system menu of an app's window has to snap the window to others. Which those are, the host
/// knows as the menu opens. Each `&` comes before the letter that picks what it is in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapMenu {
    /// The title of the menu of the other windows.
    pub title: String,
    /// The sides of another window that this one goes to, and what each says in the menu of that window.
    pub sides: [(Side, String); 4],
    /// What the item says that takes the window out of its group.
    pub leave: String,
}

/// An edge of a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// Its left edge.
    Left,
    /// Its top edge.
    Top,
    /// Its right edge.
    Right,
    /// Its bottom edge.
    Bottom,
}

impl From<wire::WindowSide> for Side {
    fn from(side: wire::WindowSide) -> Self {
        match side {
            wire::WindowSide::Left => Self::Left,
            wire::WindowSide::Top => Self::Top,
            wire::WindowSide::Right => Self::Right,
            wire::WindowSide::Bottom => Self::Bottom,
        }
    }
}

impl Side {
    pub(crate) const fn axis(self) -> Axis {
        match self {
            Self::Left | Self::Right => Axis::Across,
            Self::Top | Self::Bottom => Axis::Down,
        }
    }

    /// Where `area` has this edge.
    pub(crate) fn of(self, area: Area) -> i32 {
        let (start, end) = self.axis().span(area);
        match self {
            Self::Left | Self::Top => pixel(start),
            Self::Right | Self::Bottom => pixel(end),
        }
    }
}

/// A window of a group, as its edges move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    /// What the user sees of it.
    pub seen: Area,
    /// The least width and height it can have.
    pub least: (u32, u32),
    /// Whether it cannot change size at all.
    pub fixed: bool,
}

impl Piece {
    /// The least it can be along `axis`: one that is smaller already may stay so.
    fn least(&self, axis: Axis) -> i64 {
        let least = match axis {
            Axis::Across => self.least.0,
            Axis::Down => self.least.1,
        };
        let (start, end) = axis.span(self.seen);
        i64::from(least).min(end - start)
    }
}

/// How far the windows `moving`, which move as one, go from where the user drags them, right and
/// down: to the nearest edge within `reach` of one of `others`, beside it or in line with it, or of
/// the inside of one of `work`, the monitors' work areas. Each axis by itself.
pub(crate) fn snap(moving: &[Area], others: &[Area], work: &[Area], reach: u32) -> (i32, i32) {
    let across = shift(Axis::Across, moving, 0, others, work, reach.into());
    let down = shift(Axis::Down, moving, across, others, work, reach.into());
    (pixel(across), pixel(down))
}

/// How far `moving`, which have gone `aside` along the other axis, go along `axis`.
fn shift(
    axis: Axis,
    moving: &[Area],
    aside: i64,
    others: &[Area],
    work: &[Area],
    reach: i64,
) -> i64 {
    let shifts = moving.iter().flat_map(|window| {
        let (start, end) = axis.other().span(*window);
        let window = axis.other().with(*window, (start + aside, end + aside));
        let (start, end) = axis.span(window);
        let near = move |area: &&Area| is_near(axis, window, **area, reach);
        let others = others.iter().filter(near).flat_map(move |other| {
            let (from, to) = axis.span(*other);
            [to - start, from - end, from - start, to - end]
        });
        let work = work.iter().filter(near).flat_map(move |work| {
            let (from, to) = axis.span(*work);
            [from - start, to - end]
        });
        others.chain(work)
    });
    nearest(shifts, reach).unwrap_or(0)
}

/// How far the edge `side` of `window`, which the user drags, goes to the nearest edge within
/// `reach`: either one of `others`, or the inside of one of `work`.
pub(crate) fn snap_edge(
    window: Area,
    side: Side,
    others: &[Area],
    work: &[Area],
    reach: u32,
) -> i32 {
    let (axis, at, reach) = (side.axis(), i64::from(side.of(window)), i64::from(reach));
    let near = |area: &&Area| is_near(axis, window, **area, reach);
    let others = others.iter().filter(near).flat_map(|other| {
        let (start, end) = axis.span(*other);
        [start - at, end - at]
    });
    let work = work
        .iter()
        .filter(near)
        .map(|work| i64::from(side.of(*work)) - at);
    pixel(nearest(others.chain(work), reach).unwrap_or(0))
}

/// Whether `a` and `b` lie beside each other along `axis`, or within `reach` of that.
fn is_near(axis: Axis, a: Area, b: Area, reach: i64) -> bool {
    axis.other().shared(a, b) >= -reach
}

/// The shortest of `shifts` within `reach`.
fn nearest(shifts: impl Iterator<Item = i64>, reach: i64) -> Option<i64> {
    let within = shifts.filter(|shift| shift.abs() <= reach);
    within.min_by_key(|shift| shift.abs())
}

/// Whether `a` and `b`, both longer than `gap`, share an edge for at least `least` pixels, with no
/// more than `gap` between them.
pub(crate) fn touch(a: Area, b: Area, least: u32, gap: u32) -> bool {
    AXES.into_iter().any(|axis| {
        let apart = axis.shared(a, b).abs();
        apart <= i64::from(gap) && axis.other().shared(a, b) >= i64::from(least)
    })
}

/// Moves the edge `side` of the first of `windows` to `to`, with every other edge on the same line, as
/// far as each window may shrink. A line with a window on it that cannot change size stays.
pub(crate) fn move_line(windows: &mut [Piece], side: Side, to: i32) {
    let axis = side.axis();
    let Some(from) = windows.first().map(|piece| i64::from(side.of(piece.seen))) else {
        return;
    };
    // How far it may go: not over a window that starts or ends there.
    let (mut low, mut high) = (i64::from(i32::MIN), i64::from(i32::MAX));
    for piece in windows.iter() {
        let (start, end) = axis.span(piece.seen);
        if (start == from || end == from) && piece.fixed {
            return;
        }
        if end == from {
            low = low.max(start + piece.least(axis));
        }
        if start == from {
            high = high.min(end - piece.least(axis));
        }
    }
    let to = i64::from(to).max(low).min(high);
    let moved = |edge: i64| if edge == from { to } else { edge };
    for piece in windows {
        let (start, end) = axis.span(piece.seen);
        piece.seen = axis.with(piece.seen, (moved(start), moved(end)));
    }
}

/// `windows`, which are as large as on a monitor of `dpi`, as they are on the one of `corner`, where the
/// top left corner of the first goes. It scales the lines they lie on and not their sizes, so windows
/// that shared an edge still do.
pub(crate) fn at_scale(windows: &[Area], corner: Corner, dpi: u32) -> Vec<Area> {
    let Some(first) = windows.first().copied() else {
        return Vec::new();
    };
    let along = |axis: Axis, area: Area, to: i32| {
        let (from, _) = axis.span(first);
        let line = |edge: i64| i64::from(to) + scaled(edge - from, corner.dpi, dpi);
        let (start, end) = axis.span(area);
        axis.with(area, (line(start), line(end)))
    };
    let whole = |area: &Area| along(Axis::Down, along(Axis::Across, *area, corner.x), corner.y);
    windows.iter().map(whole).collect()
}

/// `windows` of a group, which are as large as on a monitor of `scale`, once the first of them, on one of
/// `from`, is at `to` on one of `dpi`. They keep their size unless that one changes its scale, as the group
/// may lie across two.
pub(crate) fn carried(windows: &[Area], scale: u32, from: u32, to: Area, dpi: u32) -> Vec<Area> {
    let now = if dpi == from { scale } else { dpi };
    at_scale(windows, to.corner(now), scale)
}

/// Puts edges of `windows` that lie within [`SLACK`] of each other on one line, as those of windows
/// restored from logical pixels. A window that cannot change size keeps it.
///
/// Rounding is the same for windows that start on one line, and not for where they end, as that depends on
/// their sizes too. So ends go to starts. Otherwise a window keeps its size, so that a group which is
/// saved and restored time and again stays where it is.
pub fn close_up(windows: &mut [Piece]) {
    let mut windows: Vec<&mut Piece> = windows.iter_mut().collect();
    for axis in AXES {
        // The others follow those that cannot.
        windows.sort_by_key(|piece| (!piece.fixed, axis.span(piece.seen).0));
        let mut lines: Vec<i64> = Vec::new();
        let near =
            |lines: &[i64], edge: i64| nearest(lines.iter().map(|line| line - edge), SLACK.into());
        // Where each ended at first. Once its start has moved, its end may be too far from the line it was near.
        let mut ends: Vec<i64> = Vec::new();
        for piece in &mut windows {
            let (start, end) = axis.span(piece.seen);
            let by = near(&lines, start);
            let by = by.or_else(|| near(&lines, end).filter(|_| piece.fixed));
            let (start, moved) = (start + by.unwrap_or(0), end + by.unwrap_or(0));
            lines.push(start);
            if piece.fixed {
                lines.push(moved);
            }
            ends.push(end);
            piece.seen = axis.with(piece.seen, (start, moved));
        }
        for (piece, was) in windows
            .iter_mut()
            .zip(ends)
            .filter(|(piece, _)| !piece.fixed)
        {
            let (start, moved) = axis.span(piece.seen);
            let end = near(&lines, was).map_or(moved, |by| was + by);
            lines.push(end);
            piece.seen = axis.with(piece.seen, (start, end));
        }
    }
}

/// `windows` within `work`, moved as one, and made smaller along the lines they lie on if there is no
/// room. `None` if one of them cannot be as small as that.
pub(crate) fn fit(windows: &[Piece], work: Area) -> Option<Vec<Area>> {
    let mut fitted: Vec<Area> = windows.iter().map(|piece| piece.seen).collect();
    for axis in AXES {
        let spans = || fitted.iter().map(|area| axis.span(*area));
        let low = spans().map(|(start, _)| start).min()?;
        let whole = spans().map(|(_, end)| end).max()? - low;
        let (start, end) = axis.span(work);
        let room = end - start;
        let line = |edge: i64| {
            if whole <= room {
                edge - low + low.clamp(start, end - whole)
            } else {
                start + (edge - low) * room / whole
            }
        };
        for (area, piece) in fitted.iter_mut().zip(windows) {
            let (from, to) = axis.span(*area);
            let (at, end) = (line(from), line(to));
            if end - at < piece.least(axis) || (piece.fixed && end - at != to - from) {
                return None;
            }
            *area = axis.with(*area, (at, end));
        }
    }
    Some(fitted)
}

/// `window` against the edge `side` of `to`, or of the last of `group` that is in its way there, and in
/// line with the top or the left edge of `to`.
pub(crate) fn beside(window: Area, to: Area, side: Side, group: &[Piece]) -> Area {
    let mut place = against(window, to, side);
    // Each time it gets past one more of them.
    for _ in group {
        let is_in_way = |piece: &&Piece| {
            let (width, height) = piece.seen.shared(place);
            width > 0 && height > 0
        };
        let Some(Piece { seen, .. }) = group.iter().find(is_in_way) else {
            break;
        };
        let to = match side {
            Side::Left | Side::Right => Area { y: to.y, ..*seen },
            Side::Top | Side::Bottom => Area { x: to.x, ..*seen },
        };
        place = against(window, to, side);
    }
    place
}

/// `window` against the edge `side` of `to`, in line with its top or its left edge.
fn against(window: Area, to: Area, side: Side) -> Area {
    let (x, y) = match side {
        Side::Left => (to.x.saturating_sub_unsigned(window.width), to.y),
        Side::Top => (to.x, to.y.saturating_sub_unsigned(window.height)),
        Side::Right => (to.x.saturating_add_unsigned(to.width), to.y),
        Side::Bottom => (to.x, to.y.saturating_add_unsigned(to.height)),
    };
    Area { x, y, ..window }
}

#[cfg(test)]
mod tests;
