//! Where windows go as the user drags one of them.

use crate::monitor::{Area, pixels};
use crate::snapping::{Piece, Side, carried, move_line, snap, snap_edge};

/// The windows as the user took hold of one. Where they go is worked out from this at each step, so a
/// window lets go of an edge again as the pointer goes on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    /// The windows of its group that show at their own places, or it alone. It is the first.
    pub windows: Vec<Piece>,
    /// The pixels per inch where it was.
    pub dpi: u32,
    /// The pixels per inch that they were as large as at: not those of the window they hold, if the
    /// group lay across two monitors.
    pub scale: u32,
    /// The other windows of apps that show.
    pub others: Vec<Area>,
    /// The work areas of the monitors.
    pub work: Vec<Area>,
    /// How near edges are to meet, in logical pixels.
    pub distance: u32,
}

impl Held {
    /// Where the windows go as the user drags the one they hold to `to`, on a monitor of `dpi`.
    #[must_use]
    pub fn moved(&self, to: Area, dpi: u32) -> Vec<Area> {
        let mut windows = if self.windows.len() > 1 {
            carried(&self.areas(), self.scale, self.dpi, to, dpi)
        } else {
            // At the size it has now, as one that was maximised gets its own back.
            vec![to]
        };
        let (x, y) = snap(&windows, &self.others, &self.work, self.reach(dpi));
        for window in &mut windows {
            window.x = window.x.saturating_add(x);
            window.y = window.y.saturating_add(y);
        }
        windows
    }

    /// Where the windows go as the user drags the edges `sides` of the one they hold to where `to` has
    /// them, on a monitor of `dpi`.
    #[must_use]
    pub fn resized(&self, to: Area, sides: impl IntoIterator<Item = Side>, dpi: u32) -> Vec<Area> {
        let mut pieces = self.windows.clone();
        for side in sides {
            // It meets the windows of its group too, but those that go with it.
            let still = pieces.iter().map(|piece| piece.seen);
            let still = still.filter(|area| !self.shares(side, *area));
            let others: Vec<Area> = self.others.iter().copied().chain(still).collect();
            let shift = snap_edge(to, side, &others, &self.work, self.reach(dpi));
            move_line(&mut pieces, side, side.of(to).saturating_add(shift));
        }
        pieces.iter().map(|piece| piece.seen).collect()
    }

    /// Where the windows go as the user drags the one they hold, or its edges, to `to` and out of its
    /// group: the others where they were.
    #[must_use]
    pub fn alone(&self, to: Area) -> Vec<Area> {
        let mut windows = self.areas();
        if let Some(held) = windows.first_mut() {
            *held = to;
        }
        windows
    }

    /// Whether the window they hold becomes a tab of one that they drop it on. One of a group takes that along
    /// instead, unless it is `freed` from it.
    #[must_use]
    pub const fn may_drop(&self, freed: bool) -> bool {
        freed || self.windows.len() == 1
    }

    /// Whether `area` has an edge on the line of the edge `side` of the window they hold.
    fn shares(&self, side: Side, area: Area) -> bool {
        let (start, end) = side.axis().span(area);
        let line = self.windows.first().map(|held| side.of(held.seen));
        line.is_some_and(|line| [start, end].contains(&line.into()))
    }

    /// Where the windows were.
    #[must_use]
    pub fn areas(&self) -> Vec<Area> {
        self.windows.iter().map(|window| window.seen).collect()
    }

    fn reach(&self, dpi: u32) -> u32 {
        pixels(self.distance, dpi)
    }
}

#[cfg(test)]
mod tests;
