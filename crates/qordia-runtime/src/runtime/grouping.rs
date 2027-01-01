//! Windows that are snapped together: which are, as the user drags them and they come and go, and
//! putting them back where they share their edges, as one.

mod asked;
mod called;
mod hiding;
mod saved;
mod tabbed;

use std::collections::{BTreeMap, BTreeSet};
use std::mem;

use qordia_core::{InstanceId, lock};
use qordia_types::windows_v1::WindowEventType;
use qordia_windows::{
    Area, Arrangement, DragEnd, Monitor, Out, Piece, Tabs, WindowState, bring_back, close_up,
    gather,
};

use super::Runtime;
use crate::error::RuntimeError;
pub(super) use called::{Joins, places_window};

/// The windows of groups, by instance.
type Grouped = BTreeMap<InstanceId, WindowState>;

/// What the runtime knows of the groups besides the arrangement, which the registry has.
#[derive(Default)]
pub(super) struct Grouping {
    /// Whether windows snap together, as the host knows.
    snaps: bool,
    /// The arrangement that the host has.
    told: Arrangement,
    /// Whether the user has hold of a window.
    held: bool,
    /// Their windows at the last tick.
    last: Grouped,
    /// Whether the desk has looked at `last`, as they were still.
    looked: bool,
    /// Their windows as they were last still, for each group with all of them at their own places, unless
    /// the user has moved it since.
    still: Grouped,
    /// The windows of groups that a change to the monitors tore apart, as they were in `still` before.
    torn: Grouped,
}

impl Grouping {
    /// Whether a window can be snapped to another now, or moved with its group.
    fn is_ready(&self) -> Result<(), RuntimeError> {
        if self.snaps {
            self.is_free()
        } else {
            Err(RuntimeError::NoSnapping)
        }
    }

    /// Whether the user has hold of no window, whose drag would undo what else changes them now.
    fn is_free(&self) -> Result<(), RuntimeError> {
        if self.held {
            Err(RuntimeError::CannotSnap)
        } else {
            Ok(())
        }
    }
}

impl Runtime {
    /// Has windows belong together as the settings have it.
    pub(super) fn together_as_set(&self) {
        // The windows of a user who has signed out stay as they had them until they are saved.
        if self.owner().is_some() {
            self.snap_as_set();
            self.share_as_set();
        }
    }

    /// The user took hold of a window, or of its edge.
    pub(super) fn drag_began(&self) {
        lock(&self.grouping).held = true;
    }

    /// Whether the user has hold of a window.
    pub(super) fn is_window_held(&self) -> bool {
        lock(&self.grouping).held
    }

    /// Their drag of the window of `instance`, or of its edge, is over.
    pub(super) fn drag_ended(&self, instance: &InstanceId, end: &DragEnd) {
        let monitors = self.monitors_now();
        let mut grouping = lock(&self.grouping);
        grouping.held = false;
        if self.registry().is_hidden(instance) {
            return;
        }
        let may = match end {
            DragEnd::Onto { window, .. } => self.check_sharing(instance, window),
            // Unless snapping went off meanwhile.
            DragEnd::LetGo { .. } | DragEnd::Freed if grouping.snaps => Ok(()),
            _ => return,
        };
        let done = may.and_then(|()| Ok(self.registry().dragged(instance, end, &monitors)?));
        match done {
            Ok(()) => self.rearranged(&mut grouping, instance),
            Err(error) => {
                tracing::info!(%instance, %error, "a window dropped on another is no tab");
                self.to_front(instance);
            }
        }
    }

    /// The user has the window of `instance` and its group where they want them, as the registry knows.
    fn rearranged(&self, grouping: &mut Grouping, instance: &InstanceId) {
        self.tell_groups(grouping);
        let Grouping {
            told,
            last,
            still,
            torn,
            ..
        } = grouping;
        let is_other = |other: &InstanceId| told.group_of(instance).all(|one| one != other);
        still.retain(|other, _| is_other(other));
        torn.retain(|other, _| is_other(other));
        last.clear();
    }

    /// Windows have opened or gone, which may have changed the groups.
    pub(super) fn groups_changed(&self) {
        self.tell_groups(&mut lock(&self.grouping));
    }

    /// The windows that are snapped together with that of `instance`, and those that share its frame, itself
    /// among them, in the order of their tabs, or none if it has a frame of its own. And whether it is in
    /// front there, and not hidden.
    pub(super) fn belongs_with(&self, instance: &InstanceId) -> (Vec<String>, Vec<String>, bool) {
        let registry = self.registry();
        let arrangement = registry.arrangement();
        let beside = arrangement.beside(instance).map(ToString::to_string);
        let tabs = arrangement.tabs(instance).into_iter();
        let tabs = tabs.flat_map(Tabs::windows).map(ToString::to_string);
        let is_in_front = arrangement.front(instance) == instance && !registry.is_hidden(instance);
        (beside.collect(), tabs.collect(), is_in_front)
    }

    /// Tells the host which windows belong together, if that has changed, and those who may control one that
    /// has others with it now, or that came to the front of its frame or went behind another.
    fn tell_groups(&self, grouping: &mut Grouping) {
        self.tell_of_groups(grouping, None);
    }

    /// As [`Self::tell_groups`], when the window in `out` leaves its frame and goes there.
    fn tell_of_groups(&self, grouping: &mut Grouping, out: Option<(&InstanceId, Out)>) {
        let now = self.registry().arrangement().clone();
        if now == grouping.told {
            return;
        }
        self.ports.host.arrange(&now, out);
        let before = mem::replace(&mut grouping.told, now);
        for instance in grouping.told.changed_from(&before) {
            self.tell_of(&instance, WindowEventType::WindowArranged);
        }
        for instance in grouping.told.turned_from(&before) {
            self.tell_of(&instance, WindowEventType::WindowStateChanged);
        }
    }

    /// Looks at the groups once, when their windows have been still since the last tick: one that no
    /// longer touches the others leaves, as when an app moves it, and those a pixel apart share their
    /// edges again. While the monitors change, or the user has hold of a window, a group keeps what it
    /// was.
    pub(super) fn groups_tick(&self) {
        let Some(monitors) = self.settled_monitors() else {
            return;
        };
        let mut grouping = lock(&self.grouping);
        if grouping.held {
            return;
        }
        let now = self.grouped();
        if grouping.last != now {
            grouping.last = now;
            grouping.looked = false;
            return;
        }
        if mem::replace(&mut grouping.looked, true) {
            return;
        }
        if !self.mend(&mut grouping, &now, &monitors).is_empty() {
            // They are not still before they are there.
            grouping.last.clear();
            return;
        }
        let shown = now.into_iter().filter(|(_, state)| !state.is_away());
        let shown: Grouped = shown.collect();
        let places = shown
            .iter()
            .map(|(instance, state)| (instance.clone(), state.seen));
        self.registry().settle(&places.collect());
        self.tell_groups(&mut grouping);
        let Grouping { told, still, .. } = &mut *grouping;
        for group in told.groups() {
            if group.iter().all(|instance| shown.contains_key(instance)) {
                let windows = shown.iter().filter(|(one, _)| group.contains(*one));
                still.extend(windows.map(|(one, state)| (one.clone(), *state)));
            }
        }
        self.close_gaps(&mut grouping);
    }

    /// Has the windows of each group share their edges again.
    fn close_gaps(&self, grouping: &mut Grouping) {
        let Grouping {
            told,
            last,
            still,
            torn,
            ..
        } = grouping;
        still.retain(|instance, _| last.contains_key(instance));
        torn.retain(|instance, _| last.contains_key(instance));
        let mut put = Vec::new();
        for group in told.groups() {
            let Some(mut pieces) = self.pieces(group, last) else {
                continue;
            };
            close_up(&mut pieces);
            let areas = pieces.iter().map(|piece| piece.seen);
            put.extend(others_than(last, group, areas));
        }
        self.lay_out(&put);
    }

    /// Brings each group back as one that the change to `monitors` moved, or left out of reach. Returns
    /// their windows. A group that finds no room is left out, and one with a window that is minimised
    /// or maximised waits for it.
    pub(super) fn bring_back_groups(&self, monitors: &[Monitor]) -> BTreeSet<InstanceId> {
        let mut grouping = lock(&self.grouping);
        let now = self.grouped();
        let Grouping {
            told, still, torn, ..
        } = &mut *grouping;
        let is_off = |instance: &InstanceId| {
            let now = now.get(instance);
            still.get(instance) != now || now.is_some_and(|now| bring_back(now, monitors).is_some())
        };
        for group in told.groups() {
            if !group.iter().any(is_off) || !group.iter().all(|one| still.contains_key(one)) {
                continue;
            }
            let were = still.iter().filter(|(one, _)| group.contains(*one));
            for (instance, was) in were {
                torn.entry(instance.clone()).or_insert(*was);
            }
        }
        grouping.last.clear();
        self.mend(&mut grouping, &now, monitors)
    }

    /// Puts each group back together that is torn, now that all its windows show, on the one of
    /// `monitors` where the system has put the first. Returns their windows, less those of groups that
    /// find no room, which are to go each by itself.
    fn mend(
        &self,
        grouping: &mut Grouping,
        now: &Grouped,
        monitors: &[Monitor],
    ) -> BTreeSet<InstanceId> {
        let Grouping { told, torn, .. } = grouping;
        let (mut mended, mut put) = (BTreeSet::new(), Vec::new());
        for group in told.groups() {
            let shown = self.pieces(group, now);
            let Some(were) = shown.and_then(|_| self.pieces(group, torn)) else {
                continue;
            };
            let areas = group.first().and_then(|first| {
                let scaled = torn.get(told.scaled_by(first))?;
                gather(&were, scaled.corner.dpi, now.get(first)?.seen, monitors)
            });
            torn.retain(|instance, _| !group.contains(instance));
            if let Some(areas) = areas {
                put.extend(others_than(now, group, areas));
                mended.extend(group.iter().cloned());
            }
        }
        if self.lay_out(&put) {
            mended
        } else {
            BTreeSet::new()
        }
    }

    /// Asks the host to put `windows` there, if there are any. Whether it does.
    fn lay_out(&self, windows: &[(InstanceId, Area)]) -> bool {
        if windows.is_empty() {
            return true;
        }
        let laid = self.ports.host.lay_out(windows);
        laid.inspect_err(|error| tracing::warn!(%error, "windows of a group are apart"))
            .is_ok()
    }

    /// The windows of the groups as they are, whichever has the keyboard.
    fn grouped(&self) -> Grouped {
        let registry = self.registry();
        let all = registry.arrangement().groups().iter().flatten();
        let states = all.filter_map(|instance| {
            let state = registry.window(instance).ok()?.state;
            let focused = false;
            Some((instance.clone(), WindowState { focused, ..state }))
        });
        states.collect()
    }

    /// The windows of `group` as `states` has them, if all show at their own places.
    fn pieces(&self, group: &BTreeSet<InstanceId>, states: &Grouped) -> Option<Vec<Piece>> {
        let piece = |instance: &InstanceId| self.piece_of(instance, states.get(instance)?);
        group.iter().map(piece).collect()
    }

    /// The window of `instance`, which is as `state` has it, if it shows at its own place.
    fn piece_of(&self, instance: &InstanceId, state: &WindowState) -> Option<Piece> {
        (!state.is_away()).then(|| state.piece(self.is_fixed(instance)))
    }

    /// Whether the user cannot change the size of the window of `instance`.
    fn is_fixed(&self, instance: &InstanceId) -> bool {
        self.app_of(instance).is_ok_and(|app| !app.resizable)
    }
}

/// The windows of `group` that `states` has elsewhere than at `areas`, and where they go.
fn others_than(
    states: &Grouped,
    group: &BTreeSet<InstanceId>,
    areas: impl IntoIterator<Item = Area>,
) -> Vec<(InstanceId, Area)> {
    let elsewhere = group.iter().zip(areas).filter(|(instance, area)| {
        let state = states.get(*instance);
        state.is_none_or(|state| state.seen != *area)
    });
    let put = elsewhere.map(|(instance, area)| (instance.clone(), area));
    put.collect()
}
