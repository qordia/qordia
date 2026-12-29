//! Whether windows snap together, as the settings have it, and what the user asks for in a window's
//! system menu, without dragging it.

use qordia_core::{InstanceId, Limit, lock};
use qordia_modules::{SNAP_DISTANCE, SNAP_WINDOWS};
use qordia_windows::{
    Area, Corner, DragEnd, Monitor, Piece, Side, Size, SnapMenu, Snapping, WindowState, snap_to,
};

use super::{Grouping, Runtime};
use crate::error::RuntimeError;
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

/// Where a window goes: to the edge `side` of the window of `to`.
#[derive(Debug)]
pub(in crate::runtime) struct Beside {
    pub(super) to: InstanceId,
    pub(super) side: Side,
    /// The size its content is to have, if there is room. Else it keeps the one it has.
    pub(super) size: Option<Size>,
    /// The app or module that sends it there, by its window. The user, if none.
    pub(super) by: Option<InstanceId>,
}

impl Runtime {
    /// How near windows meet as the user drags them, as the settings have it now. `None` if they do not
    /// snap together, or not on this host.
    pub(super) fn snap_distance(&self) -> Option<u32> {
        if !self.ports.host.snaps() || !self.is_on(SNAP_WINDOWS) {
            return None;
        }
        let distance = self.own_value_for(SNAP_DISTANCE, self.owner())?;
        u32::try_from(distance.as_u64()?).ok()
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
        let beside = Beside {
            to: to.clone(),
            side,
            size: None,
            by: None,
        };
        self.snap_or_stay(instance, &beside);
    }

    /// As [`Self::snap`], where nobody waits to hear why not.
    pub(in crate::runtime) fn snap_or_stay(
        &self,
        instance: &InstanceId,
        beside: &Beside,
    ) -> Option<(Corner, Size)> {
        let snapped = self.snap(instance, beside);
        let snapped = snapped.inspect_err(|error| {
            tracing::info!(%instance, to = %beside.to, %error, "a window stays where it is");
        });
        snapped.ok()
    }

    /// Takes the window of `instance` out of its group, as if the user had dragged it out.
    pub(in crate::runtime) fn leave_asked(&self, instance: &InstanceId) {
        let mut grouping = lock(&self.grouping);
        self.registry().dragged(instance, &DragEnd::Freed, &[]);
        self.rearranged(&mut grouping, instance);
    }

    /// Puts the window of `instance` where `beside` says, and in the group there. Answers where its top left
    /// corner and what the size of its content is then.
    pub(super) fn snap(
        &self,
        instance: &InstanceId,
        beside: &Beside,
    ) -> Result<(Corner, Size), RuntimeError> {
        let monitors = self.monitors_now();
        let mut grouping = lock(&self.grouping);
        let instance = grouping.told.known_as(instance).clone();
        if instance == *grouping.told.known_as(&beside.to) {
            let why = "a window cannot be snapped to its own frame";
            return Err(RuntimeError::BadCall(why.to_owned()));
        }
        let (state, window) = self.piece(&instance)?;
        let wish = beside
            .size
            .map_or(window, |size| state.sized(size).piece(window.fixed));
        let dpi = state.corner.dpi;
        let (area, mut put) =
            self.room(&grouping, beside, Some(&instance), wish, dpi, &monitors)?;
        if area != window.seen {
            put.push((instance.clone(), area));
        }
        if !put.is_empty() {
            self.ports.host.lay_out(&put)?;
        }
        self.registry().snapped(&instance, &beside.to);
        self.rearranged(&mut grouping, &instance);
        Ok(state.framed(area))
    }

    /// Where a window opens with content of `size` that goes where `beside` says, if it is framed as the one
    /// there is.
    pub(super) fn place_beside(
        &self,
        beside: &Beside,
        size: Size,
        fixed: bool,
    ) -> Result<(Corner, Size), RuntimeError> {
        let monitors = self.monitors_now();
        let grouping = lock(&self.grouping);
        let (to, _) = self.piece(&beside.to)?;
        let window = to.sized(size).piece(fixed);
        let (area, _) = self.room(&grouping, beside, None, window, to.corner.dpi, &monitors)?;
        Ok(to.framed(area))
    }

    /// Where `window`, which is as large as on a monitor of `dpi`, goes to be where `beside` says, with the
    /// windows there that make room for it, and where those go. It is that of `instance`, which the groups know
    /// its frame by, unless it has yet to open.
    fn room(
        &self,
        grouping: &Grouping,
        beside: &Beside,
        instance: Option<&InstanceId>,
        window: Piece,
        dpi: u32,
        monitors: &[Monitor],
    ) -> Result<(Area, Vec<(InstanceId, Area)>), RuntimeError> {
        grouping.is_ready()?;
        let Beside { to, side, by, .. } = beside;
        let others = grouping.told.others(to);
        let others: Vec<&InstanceId> = others.filter(|other| Some(*other) != instance).collect();
        Limit::WindowsPerGroup.check(others.len() + 2)?;
        // One that is maximised or aside is in nobody's way.
        let others = others.into_iter();
        let others = others.filter_map(|other| Some((other, self.piece(other).ok()?.1)));
        let group = [(to, self.piece(to)?.1)].into_iter().chain(others);
        let (ids, pieces): (Vec<&InstanceId>, Vec<Piece>) = group.unzip();
        let areas = snap_to(window, dpi, &pieces, *side, monitors);
        let mut areas = areas.ok_or(RuntimeError::NoRoom)?;
        let area = areas.pop().ok_or(RuntimeError::NoRoom)?;
        let all = ids.into_iter().zip(pieces).zip(areas);
        let moved = all.filter(|((_, piece), area)| piece.seen != *area);
        let moved: Vec<_> = moved.map(|((id, _), area)| (id.clone(), area)).collect();
        if let Some(by) = by
            && !moved.is_empty()
        {
            let who = self.owner_of(by)?;
            let frames = moved.iter().map(|(window, _)| window);
            let mut windows = frames.flat_map(|window| grouping.told.sharing(window));
            if !windows.all(|window| self.check_control(who, window).is_ok()) {
                return Err(RuntimeError::NoRoom);
            }
        }
        Ok((area, moved))
    }

    /// The window of `instance`, which has to show at its own place, and not be aside.
    pub(super) fn piece(
        &self,
        instance: &InstanceId,
    ) -> Result<(WindowState, Piece), RuntimeError> {
        let state = self.registry().window(instance)?.state;
        let piece = self.piece_of(instance, &state).filter(|_| !state.aside);
        Ok((state, piece.ok_or(RuntimeError::CannotSnap)?))
    }
}

fn snap_menu(texts: &Texts<'_>) -> SnapMenu {
    SnapMenu {
        title: texts.phrase(SNAP_MENU, &[]),
        sides: SIDES.map(|(side, says)| (side, texts.phrase(says, &[]))),
        leave: texts.phrase(LEAVE_GROUP, &[]),
    }
}
