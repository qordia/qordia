//! Whether windows snap together, as the settings have it, and what the user asks for in a window's
//! system menu, without dragging it.

use qordia_core::{InstanceId, lock};
use qordia_modules::{SNAP_DISTANCE, SNAP_WINDOWS};
use qordia_windows::{
    Area, Arrangement, DragEnd, Monitor, Piece, Side, SnapMenu, Snapping, WindowState, snap_to,
};

use super::Runtime;
use crate::runtime::texts::{Phrase, Texts};

/// The menu of the windows that a window can snap to, and in the menu of each the sides of it. In each
/// phrase `&` comes before the letter that picks it.
const SNAP_MENU: Phrase = ("snapMenu", "Sna&p to");
const SIDES: [(Side, Phrase); 4] = [
    (Side::Left, ("snapLeft", "To its &left")),
    (Side::Right, ("snapRight", "To its &right")),
    (Side::Top, ("snapAbove", "&Above it")),
    (Side::Bottom, ("snapBelow", "&Below it")),
];
/// The item that takes a window out of the group it is snapped to.
const LEAVE_GROUP: Phrase = ("leaveGroup", "Leave the &group");

impl Runtime {
    /// How near windows meet as the user drags them, as the settings have it now. `None` if they do not
    /// snap together, or not on this host.
    pub(super) fn snap_distance(&self) -> Option<u32> {
        if !self.ports.host.snaps() {
            return None;
        }
        let owner = self.owner();
        let value = |name| self.own_value_for(name, owner.clone());
        let is_on = value(SNAP_WINDOWS)?.as_bool()?;
        let distance = u32::try_from(value(SNAP_DISTANCE)?.as_u64()?).ok()?;
        is_on.then_some(distance)
    }

    /// Has windows snap together as the settings have it. If they no longer do, no group stays.
    pub(in crate::runtime) fn snap_as_set(&self) {
        // The windows of a user who has signed out stay as they had them until they are saved.
        if self.owner().is_none() {
            return;
        }
        let how = self.snap_distance().map(|distance| Snapping {
            distance,
            menu: snap_menu(&self.texts()),
        });
        let mut grouping = lock(&self.grouping);
        grouping.snaps = how.is_some();
        self.ports.host.snap(how);
        if !grouping.snaps {
            self.registry().part();
            self.tell_groups(&mut grouping);
        }
    }

    /// The user picked in the system menu of the window of `instance` that it goes to `side` of the window
    /// of `to`.
    pub(in crate::runtime) fn snap_asked(
        &self,
        instance: &InstanceId,
        to: &InstanceId,
        side: Side,
    ) {
        let monitors = self.monitors_now();
        let mut grouping = lock(&self.grouping);
        if !grouping.snaps {
            return;
        }
        let Some(places) = self.places_at(&grouping.told, instance, to, side, &monitors) else {
            tracing::info!(%instance, %to, "a window stays where it is, as there is no room beside another");
            return;
        };
        if self.lay_out(&places) {
            self.registry().snapped(instance, to);
            self.rearranged(&mut grouping, instance);
        }
    }

    /// The user picked there that it leaves its group, as if they had dragged it out.
    pub(in crate::runtime) fn leave_asked(&self, instance: &InstanceId) {
        let mut grouping = lock(&self.grouping);
        self.registry().dragged(instance, &DragEnd::Freed, &[]);
        self.rearranged(&mut grouping, instance);
    }

    /// Where the window of `instance` goes at `side` of that of `to`, and the windows of the group that
    /// `to` has in `arrangement`. `None` if either does not show at its own place, or there is no room.
    fn places_at(
        &self,
        arrangement: &Arrangement,
        instance: &InstanceId,
        to: &InstanceId,
        side: Side,
        monitors: &[Monitor],
    ) -> Option<Vec<(InstanceId, Area)>> {
        let (state, window) = self.piece(instance)?;
        let others = arrangement.others(to).filter(|other| *other != instance);
        let others = others.filter_map(|other| Some((other, self.piece(other)?.1)));
        let group = [(to, self.piece(to)?.1)].into_iter().chain(others);
        let (ids, pieces): (Vec<&InstanceId>, Vec<Piece>) = group.unzip();
        let areas = snap_to(window, state.corner.dpi, &pieces, side, monitors)?;
        let ids = ids.into_iter().chain([instance]).cloned();
        Some(ids.zip(areas).collect())
    }

    /// The window of `instance`, if it shows at its own place.
    fn piece(&self, instance: &InstanceId) -> Option<(WindowState, Piece)> {
        let state = self.registry().window(instance).ok()?.state;
        Some((state, self.piece_of(instance, &state)?))
    }
}

fn snap_menu(texts: &Texts<'_>) -> SnapMenu {
    SnapMenu {
        title: texts.phrase(SNAP_MENU, &[]),
        sides: SIDES.map(|(side, says)| (side, texts.phrase(says, &[]))),
        leave: texts.phrase(LEAVE_GROUP, &[]),
    }
}
