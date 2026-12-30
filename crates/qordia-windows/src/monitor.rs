//! Monitors, which windows are on them, and where windows go once they have changed.

use core::cmp::Reverse;
use core::slice;

use qordia_types::monitor_v1 as wire;
use qordia_types::workspace_v1::{Bounds, SavedMonitor};

use crate::axis::Axis;
use crate::event::WindowState;
use crate::geometry::{Corner, DPI, Size, logical, physical, pixel};
use crate::registry::Window;
use crate::spec::Kind;

/// The height of a title bar, in logical pixels.
const TITLE: u32 = 30;
/// How much of a title bar the user needs to take hold of a window, in logical pixels.
const GRIP: u32 = 100;

/// A part of the desktop, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    /// Its left edge.
    pub x: i32,
    /// Its top edge.
    pub y: i32,
    /// Its width.
    pub width: u32,
    /// Its height.
    pub height: u32,
}

impl Area {
    /// Where a window is, from its `corner` and the `size` of its content.
    pub(crate) fn of(corner: Corner, size: Size) -> Self {
        Self {
            x: corner.x,
            y: corner.y,
            width: pixels(size.width(), corner.dpi),
            height: pixels(size.height().saturating_add(TITLE), corner.dpi),
        }
    }

    /// The window that is there on a monitor of `dpi`, as [`Self::of`] has it.
    pub(crate) fn window(self, dpi: u32) -> (Corner, Size) {
        let height = length(self.height, dpi).saturating_sub(TITLE);
        let size = Size::nearest(Kind::App, length(self.width, dpi), height);
        (self.corner(dpi), size)
    }

    /// Its top left corner, on a monitor of `dpi`.
    pub(crate) const fn corner(self, dpi: u32) -> Corner {
        Corner {
            x: self.x,
            y: self.y,
            dpi,
        }
    }

    /// Whether the point at `x` and `y` is in it.
    #[must_use]
    pub fn holds(self, x: i32, y: i32) -> bool {
        let is_along = |from: i32, length: u32, at: i32| at >= from && at.abs_diff(from) < length;
        is_along(self.x, self.width, x) && is_along(self.y, self.height, y)
    }

    /// The width and height of the part it shares with `other`.
    pub(crate) fn shared(self, other: Self) -> (i64, i64) {
        let along = |axis: Axis| axis.shared(self, other).max(0);
        (along(Axis::Across), along(Axis::Down))
    }
}

/// A monitor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Monitor {
    /// The system's name for it.
    pub name: Option<String>,
    /// All of it.
    pub area: Area,
    /// What the taskbar leaves of it.
    pub work: Area,
    /// Its pixels per inch, as the system scales it: 96 for no scaling.
    pub dpi: u32,
}

impl Monitor {
    /// The place in its work area nearest to `corner` where a window of `size` fits, made smaller if
    /// it does not.
    fn fit(&self, corner: Corner, size: Size) -> (Corner, Size) {
        let (_, room) = self.work.window(self.dpi);
        let (width, height) = (size.width(), size.height());
        let size = Size::nearest(
            Kind::App,
            width.min(room.width()),
            height.min(room.height()),
        );
        let window = Area::of(
            Corner {
                dpi: self.dpi,
                ..corner
            },
            size,
        );
        let within = |at: i32, length: u32, start: i32, room: u32| {
            let last = start.saturating_add_unsigned(room.saturating_sub(length));
            at.clamp(start, last)
        };
        let corner = Corner {
            x: within(corner.x, window.width, self.work.x, self.work.width),
            y: within(corner.y, window.height, self.work.y, self.work.height),
            dpi: self.dpi,
        };
        (corner, size)
    }

    /// The monitor as a window at `dpi` sees it: in logical pixels at that window's scale, which
    /// is how the window system reads the logical positions that window is moved to.
    #[must_use]
    pub fn seen_at(&self, dpi: u32) -> wire::Monitor {
        let rect = |area: Area| wire::Rect {
            x: logical(area.x.into(), dpi),
            y: logical(area.y.into(), dpi),
            width: logical(area.width.into(), dpi),
            height: logical(area.height.into(), dpi),
        };
        wire::Monitor {
            name: self.name.clone(),
            area: rect(self.area),
            work: rect(self.work),
            dpi: self.dpi.into(),
        }
    }

    /// Where a window of `size` at `corner` is on it.
    fn bounds(&self, corner: Corner, size: Size) -> Bounds {
        let along = |at: i32, start: i32| logical(i64::from(at) - i64::from(start), self.dpi);
        Bounds {
            x: along(corner.x, self.area.x),
            y: along(corner.y, self.area.y),
            width: size.width().into(),
            height: size.height().into(),
        }
    }

    /// Where a window at `bounds` on it is.
    pub(crate) fn place_of(&self, bounds: &Bounds) -> (Corner, Size) {
        placed(self.area.corner(self.dpi), bounds)
    }

    /// Whether it is where the monitor `saved` was, and as large.
    fn fills(&self, saved: &SavedMonitor) -> bool {
        let now = self.saved();
        (now.x, now.y, now.width, now.height) == (saved.x, saved.y, saved.width, saved.height)
    }

    fn saved(&self) -> SavedMonitor {
        SavedMonitor {
            name: self.name.clone(),
            x: self.area.x.into(),
            y: self.area.y.into(),
            width: self.area.width.into(),
            height: self.area.height.into(),
            dpi: self.dpi.into(),
        }
    }
}

/// The monitor that has most of `window`, and where its own place is on it. `None` without monitors.
#[must_use]
pub fn locate(window: &Window, monitors: &[Monitor]) -> Option<(SavedMonitor, Bounds)> {
    let (monitor, corner, size) = own_place(window, monitors)?;
    Some((monitor.saved(), monitor.bounds(corner, size)))
}

/// The monitor that has most of `window`, and its own place there: where it is, or goes back to from
/// being maximised. One maximised on another monitor than its own place is on has a place like it on
/// that one. `None` without monitors.
#[must_use]
pub fn own_place<'a>(
    window: &Window,
    monitors: &'a [Monitor],
) -> Option<(&'a Monitor, Corner, Size)> {
    let monitor = nearest(window.state.corner, window.state.size, monitors)?;
    let (corner, size) = window.own;
    let from = nearest(corner, size, monitors)?;
    if from == monitor {
        return Some((monitor, corner, size));
    }
    let bounds = from.bounds(corner, size);
    let (corner, size) = restore(&from.saved(), &bounds, slice::from_ref(monitor))?;
    Some((monitor, corner, size))
}

/// Where a window goes that was at `bounds` on the monitor `saved`: there, or else within the work
/// area of the monitor that takes its place. `None` without monitors.
#[must_use]
pub fn restore(
    saved: &SavedMonitor,
    bounds: &Bounds,
    monitors: &[Monitor],
) -> Option<(Corner, Size)> {
    let monitor = stand_in(saved, monitors)?;
    let (corner, size) = monitor.place_of(bounds);
    let unchanged = monitor.fills(saved) && i64::from(monitor.dpi) == saved.dpi;
    let reached = |monitor: &Monitor| in_reach(corner, size, monitor.work);
    if unchanged && monitors.iter().any(reached) {
        return Some((corner, size));
    }
    Some(monitor.fit(corner, size))
}

/// The one of `monitors` that is where `saved` was, or else has its name, or else the first.
pub(crate) fn stand_in<'a>(saved: &SavedMonitor, monitors: &'a [Monitor]) -> Option<&'a Monitor> {
    let same = monitors.iter().find(|monitor| monitor.fills(saved));
    let has_name = |monitor: &&Monitor| saved.name.is_some() && monitor.name == saved.name;
    let named = || monitors.iter().find(has_name);
    same.or_else(named).or_else(|| monitors.first())
}

/// Where a window was that was at `bounds` on the monitor `saved`.
pub(crate) fn saved_place(saved: &SavedMonitor, bounds: &Bounds) -> (Corner, Size) {
    let origin = Corner {
        x: pixel(saved.x),
        y: pixel(saved.y),
        dpi: u32::try_from(saved.dpi).unwrap_or(DPI),
    };
    placed(origin, bounds)
}

/// Where a window is at `bounds` on the monitor whose top left corner is `origin`.
fn placed(origin: Corner, bounds: &Bounds) -> (Corner, Size) {
    let along = |start: i32, offset: i64| start.saturating_add(physical(offset, origin.dpi));
    let corner = Corner {
        x: along(origin.x, bounds.x),
        y: along(origin.y, bounds.y),
        ..origin
    };
    let axis = |length: i64| u32::try_from(length.max(0)).unwrap_or(u32::MAX);
    let size = Size::nearest(Kind::App, axis(bounds.width), axis(bounds.height));
    (corner, size)
}

/// Where `window` goes so the user can reach it, if they cannot. A maximised window is the
/// system's to place, so it stays while its title bar lies on a monitor, even where the work area
/// no longer reaches, as under a strip a program keeps there.
#[must_use]
pub fn bring_back(window: &WindowState, monitors: &[Monitor]) -> Option<Corner> {
    let bounds = |monitor: &Monitor| {
        if window.maximised {
            monitor.area
        } else {
            monitor.work
        }
    };
    let (corner, size) = (window.corner, window.size);
    if monitors
        .iter()
        .any(|monitor| in_reach(corner, size, bounds(monitor)))
    {
        return None;
    }
    let (corner, _) = nearest(corner, size, monitors)?.fit(corner, size);
    Some(corner)
}

/// Where a window maximised at `outer` goes to fill `work`, the work area of its monitor, as the
/// system fills it, if it does not. Its frame, as much as `outer` is wider than the `inner_width`
/// within, hangs evenly over each edge of the work area. For a system that does not fit maximised
/// windows to a new work area itself (ADR 0010).
#[must_use]
pub fn fitted(outer: Area, inner_width: u32, work: Area) -> Option<Area> {
    let over = outer.width.saturating_sub(inner_width) / 2;
    let wider = |length: u32| length.saturating_add(over.saturating_mul(2));
    let before = |start: i32| start.saturating_sub_unsigned(over);
    let fits = Area {
        x: before(work.x),
        y: before(work.y),
        width: wider(work.width),
        height: wider(work.height),
    };
    (outer != fits).then_some(fits)
}

/// What of a window stays where it is as the window goes from `before` to `after`: the smaller of the
/// two, if it lies in the other and the window's top left corner moves. A system that draws a window
/// from that corner then shows it out of place until the window has drawn itself again.
#[must_use]
pub fn stays(before: Area, after: Area) -> Option<Area> {
    if (before.x, before.y) == (after.x, after.y) {
        return None;
    }
    let holds = |whole: Area, part: Area| {
        whole.shared(part) == (i64::from(part.width), i64::from(part.height))
    };
    [(after, before), (before, after)]
        .into_iter()
        .find_map(|(whole, part)| holds(whole, part).then_some(part))
}

/// The monitor that has most of a window of `size` at `corner`, or else the first.
fn nearest(corner: Corner, size: Size, monitors: &[Monitor]) -> Option<&Monitor> {
    holds_most(monitors, Area::of(corner, size))
}

/// The one of `monitors` that has most of `area`, or else the first.
pub(crate) fn holds_most(monitors: &[Monitor], area: Area) -> Option<&Monitor> {
    monitors.iter().min_by_key(|monitor| {
        let (width, height) = monitor.area.shared(area);
        Reverse(width.saturating_mul(height))
    })
}

/// Whether the user can take hold of a window by its title bar within `bounds`. The top of a
/// maximised window is a little above its monitor.
fn in_reach(corner: Corner, size: Size, bounds: Area) -> bool {
    let title = Area {
        height: pixels(TITLE, corner.dpi),
        ..Area::of(corner, size)
    };
    let (width, height) = bounds.shared(title);
    width >= i64::from(pixels(GRIP, corner.dpi)) && height * 2 >= i64::from(title.height)
}

/// A length of `pixels` physical ones in logical ones, at `dpi`.
pub(crate) fn length(pixels: u32, dpi: u32) -> u32 {
    u32::try_from(logical(pixels.into(), dpi)).unwrap_or(u32::MAX)
}

/// A length of logical pixels in physical ones, at `dpi`.
pub(crate) fn pixels(length: u32, dpi: u32) -> u32 {
    physical(length.into(), dpi).unsigned_abs()
}

#[cfg(test)]
mod tests;
