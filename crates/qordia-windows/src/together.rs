//! Where the windows of a group go as one, when the monitors are not as they were.

use qordia_types::workspace_v1::{Bounds, SavedMonitor};

use crate::event::WindowState;
use crate::geometry::{Corner, Position, Size, scaled};
use crate::monitor::{Area, Monitor, holds_most, restore, saved_place, stand_in};
use crate::placement::pixel;
use crate::snapping::{Piece, Side, at_scale, beside, carried, fit};
use crate::spec::Kind;

/// A window of a saved layout.
#[derive(Clone, Copy, Debug)]
pub struct Saved<'a> {
    /// The monitor it was on.
    pub monitor: &'a SavedMonitor,
    /// Where it was there.
    pub bounds: &'a Bounds,
    /// Whether it cannot change size.
    pub fixed: bool,
}

/// Where the windows of a group go that were at `saved`: each where it was, or all as one on the
/// monitor that takes the place of the first one's, made smaller together if there is no room. `None`
/// if one of them cannot be as small as that, or without monitors: then each goes where [`restore`]
/// has it.
#[must_use]
pub fn restore_together(saved: &[Saved<'_>], monitors: &[Monitor]) -> Option<Vec<(Corner, Size)>> {
    let were = saved.iter().map(|w| saved_place(w.monitor, w.bounds));
    let were: Vec<(Corner, Size)> = were.collect();
    let each = saved.iter().map(|w| restore(w.monitor, w.bounds, monitors));
    if were.iter().copied().map(Some).eq(each) {
        return Some(were);
    }
    let first = saved.first()?;
    let (from, _) = were.first()?;
    let monitor = stand_in(first.monitor, monitors)?;
    let (to, _) = monitor.place_of(first.bounds);
    let piece = |(window, (corner, size)): (&Saved<'_>, &(Corner, Size))| {
        let least = Area::of(*corner, Size::min(Kind::App));
        Piece {
            seen: Area::of(*corner, *size),
            least: (least.width, least.height),
            fixed: window.fixed,
        }
    };
    let pieces: Vec<Piece> = saved.iter().zip(&were).map(piece).collect();
    let areas = fit_on(monitor, &pieces, to, from.dpi)?;
    Some(areas.iter().map(|area| area.window(monitor.dpi)).collect())
}

/// Where the windows of a group go that were `windows`, on a monitor of `dpi`, now that the system has
/// put the first of them at `first`: all as one, on the monitor that is there. `None` as for
/// [`restore_together`].
#[must_use]
pub fn gather(windows: &[Piece], dpi: u32, first: Area, monitors: &[Monitor]) -> Option<Vec<Area>> {
    let monitor = holds_most(monitors, first)?;
    fit_on(monitor, windows, first.corner(monitor.dpi), dpi)
}

/// Where the windows go when the user sends `window`, from a monitor of `dpi`, to the edge `side` of the
/// first of `group`, or past those of the group that are there already. Only `window` moves if the monitor
/// of that one has room for it. Otherwise all move there, as one. The place of `window` is the last. `None`
/// as for [`restore_together`].
#[must_use]
pub fn snap_to(
    window: Piece,
    dpi: u32,
    group: &[Piece],
    side: Side,
    monitors: &[Monitor],
) -> Option<Vec<Area>> {
    let to = group.first()?.seen;
    let monitor = holds_most(monitors, to)?;
    let sized = moved_to(&[window], to.corner(monitor.dpi), dpi);
    let window = sized.first()?;
    let seen = beside(window.seen, to, side, group);
    let window = Piece { seen, ..*window };
    if fit(&[window], monitor.work) == Some(vec![seen]) {
        return Some(group.iter().map(|piece| piece.seen).chain([seen]).collect());
    }
    let mut all = group.to_vec();
    all.push(window);
    fit(&all, monitor.work)
}

/// Where the windows of a group go as an app puts the first of them, which is as `state` has it, at exactly
/// `position`, in the work area or not, and the `others` along. They are as large as on a monitor of `scale`,
/// and stay so unless the one there has another scale than the first window has. Whether it has comes with it.
#[must_use]
pub fn move_together(
    state: &WindowState,
    others: &[Area],
    scale: u32,
    position: Position,
    monitors: &[Monitor],
) -> (Vec<Area>, bool) {
    let WindowState { corner, seen, .. } = *state;
    let along = |to: i32, corner_at: i32, seen_at: i32| {
        pixel(to, corner.dpi).saturating_add(seen_at.saturating_sub(corner_at))
    };
    let to = Area {
        x: along(position.x, corner.x, seen.x),
        y: along(position.y, corner.y, seen.y),
        ..seen
    };
    // On none, it keeps its scale.
    let there = holds_most(monitors, to).filter(|monitor| {
        let (width, height) = monitor.area.shared(to);
        width > 0 && height > 0
    });
    let dpi = there.map_or(corner.dpi, |monitor| monitor.dpi);
    let windows: Vec<Area> = [seen].iter().chain(others).copied().collect();
    let areas = carried(&windows, scale, corner.dpi, to, dpi);
    (areas, dpi != corner.dpi)
}

/// `windows`, from a monitor of `dpi`, as one in the work area of `monitor`, with the first at `to` or
/// as near as they fit.
fn fit_on(monitor: &Monitor, windows: &[Piece], to: Corner, dpi: u32) -> Option<Vec<Area>> {
    fit(&moved_to(windows, to, dpi), monitor.work)
}

/// `windows`, from a monitor of `dpi`, as large as they are on the one of `to`, with the first there.
fn moved_to(windows: &[Piece], to: Corner, dpi: u32) -> Vec<Piece> {
    let seen: Vec<Area> = windows.iter().map(|piece| piece.seen).collect();
    let least = |least: u32| u32::try_from(scaled(least.into(), to.dpi, dpi)).unwrap_or(u32::MAX);
    let scaled = at_scale(&seen, to, dpi).into_iter().zip(windows);
    let pieces = scaled.map(|(seen, piece)| Piece {
        seen,
        least: (least(piece.least.0), least(piece.least.1)),
        fixed: piece.fixed,
    });
    pieces.collect()
}

#[cfg(test)]
mod tests;
