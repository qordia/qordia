//! Which app windows belong together, as the user snapped them or made them tabs.

mod tabs;

use std::collections::{BTreeMap, BTreeSet};

use qordia_core::{InstanceId, Limit};

use crate::monitor::{Area, Monitor, holds_most};
use crate::snapping::{SLACK, touch};
pub use tabs::Tabs;

/// How much of an edge two windows share for one to join the other, in physical pixels. A group
/// holds for as long as they share any.
const CONTACT: u32 = 24;

/// The windows of a group.
type Group = BTreeSet<InstanceId>;

/// What the user sees of each window that shows at its own place, neither minimised, maximised nor
/// full screen. Of a frame, only the window that groups know it by.
pub type Places = BTreeMap<InstanceId, Area>;

/// The groups of windows that are snapped together: each of two or more, and of
/// [`Limit::WindowsPerGroup`] at most, with no window in two of them. Windows that are tabs of one frame
/// count as one, and the groups know it by one of them ([`Self::known_as`]). So what is said here of a
/// window that shares a frame is said of that frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Arrangement {
    groups: Vec<Group>,
    /// Of each group that the user has moved, the window that [`Self::scaled_by`] answers.
    scaled: BTreeSet<InstanceId>,
    frames: Vec<Tabs>,
}

impl Arrangement {
    /// The groups.
    #[must_use]
    pub fn groups(&self) -> &[BTreeSet<InstanceId>] {
        &self.groups
    }

    /// The windows of the group that `instance` is in, first the one that it knows the frame of `instance`
    /// by.
    pub fn group_of<'a>(
        &'a self,
        instance: &'a InstanceId,
    ) -> impl Iterator<Item = &'a InstanceId> {
        core::iter::once(self.known_as(instance)).chain(self.others(instance))
    }

    /// The other windows of the group that `instance` is in.
    pub fn others<'a>(&'a self, instance: &'a InstanceId) -> impl Iterator<Item = &'a InstanceId> {
        let instance = self.known_as(instance);
        let group = self.groups.iter().find(|group| group.contains(instance));
        let all = group.into_iter().flatten();
        all.filter(move |other| *other != instance)
    }

    /// The window whose monitor's scale all of the group of `instance` has, as it may lie across two.
    #[must_use]
    pub fn scaled_by<'a>(&'a self, instance: &'a InstanceId) -> &'a InstanceId {
        let mut others = self.others(instance);
        let scaled = others.find(|other| self.scaled.contains(*other));
        scaled.unwrap_or_else(|| self.known_as(instance))
    }

    /// Notes that [`Self::scaled_by`] is `instance` for its group, now that the user has moved it.
    pub fn scale_by(&mut self, instance: &InstanceId) {
        let instance = self.known_as(instance).clone();
        let group = self.take(&instance);
        self.scaled.retain(|scaled| !group.contains(scaled));
        self.scaled.insert(instance);
        self.keep(group);
    }

    /// Looks at every group, with its windows at `places`: one that touches no other of its group
    /// leaves it, and a group in two parts is two. A group stays as it is while one of its windows is
    /// at none.
    pub fn settle(&mut self, places: &Places) {
        for group in core::mem::take(&mut self.groups) {
            self.keep_parts(&group, places);
        }
    }

    /// Has the group of `instance`, or it alone, join the windows that it touches on the same one of
    /// `monitors`, as the user let go of it there. It looks at that group first, as [`Self::settle`]
    /// does. A group that would be too large stays apart.
    pub fn join_touched(&mut self, instance: &InstanceId, places: &Places, monitors: &[Monitor]) {
        let instance = self.known_as(instance).clone();
        let group = self.take(&instance);
        self.keep_parts(&group, places);
        let mut own = self.take(&instance);
        let joins = |a: Area, b: Area| {
            touch(a, b, CONTACT, 0) && holds_most(monitors, a) == holds_most(monitors, b)
        };
        let touched = places.iter().filter(|(other, theirs)| {
            let mut mine = own.iter().filter_map(|instance| places.get(instance));
            !own.contains(*other) && mine.any(|mine| joins(*mine, **theirs))
        });
        let touched: Vec<&InstanceId> = touched.map(|(other, _)| other).collect();
        for other in touched {
            if own.contains(other) {
                continue;
            }
            let theirs = self.take(other);
            if Limit::WindowsPerGroup
                .check(own.len() + theirs.len())
                .is_ok()
            {
                own.extend(theirs);
            } else {
                self.keep(theirs);
            }
        }
        self.keep(own);
    }

    /// Has `instance` leave its group for that of `to`, unless that has as many windows as it may.
    pub fn move_to(&mut self, instance: &InstanceId, to: &InstanceId) {
        self.leave(instance);
        let mut group = self.take(&self.known_as(to).clone());
        if Limit::WindowsPerGroup.check(group.len() + 1).is_ok() {
            group.insert(self.known_as(instance).clone());
        }
        self.keep(group);
    }

    /// Makes `windows` a group, less those in another and those over the limit, as a layout has them.
    pub fn join(&mut self, windows: impl IntoIterator<Item = InstanceId>) {
        let is_free = |instance: &InstanceId| self.others(instance).next().is_none();
        let known = windows.into_iter();
        let known = known.map(|instance| self.known_as(&instance).clone());
        let group = known.filter(is_free);
        let group = group.take(Limit::WindowsPerGroup.max()).collect();
        self.keep(group);
    }

    /// Ends every group.
    pub fn part(&mut self) {
        self.groups.clear();
        self.scaled.clear();
    }

    /// Takes `instance` out of its group. The others stay together until [`Self::settle`] parts them.
    pub fn leave(&mut self, instance: &InstanceId) {
        let instance = self.known_as(instance).clone();
        let mut group = self.take(&instance);
        group.remove(&instance);
        self.scaled.remove(&instance);
        self.keep(group);
    }

    /// The group of `instance`, which is no longer here, or it alone.
    fn take(&mut self, instance: &InstanceId) -> Group {
        let at = self
            .groups
            .iter()
            .position(|group| group.contains(instance));
        at.map_or_else(
            || Group::from([instance.clone()]),
            |at| self.groups.swap_remove(at),
        )
    }

    /// Keeps the windows of `group` in as many groups as it is in parts, each window touching another
    /// of its part.
    fn keep_parts(&mut self, group: &Group, places: &Places) {
        let place = |instance: &InstanceId| Some((instance.clone(), *places.get(instance)?));
        let Some(mut left) = group.iter().map(place).collect::<Option<Places>>() else {
            return self.keep(group.clone());
        };
        // Each pass takes a window out of those left, so there are at most as many passes.
        while let Some(first) = left.pop_first() {
            let mut part = Group::new();
            let mut found = vec![first];
            while let Some((instance, area)) = found.pop() {
                found.extend(left.extract_if(.., |_, other| touch(area, *other, 1, SLACK)));
                part.insert(instance);
            }
            self.keep(part);
        }
    }

    /// Keeps `group`, unless it is of one window.
    fn keep(&mut self, group: Group) {
        debug_assert!(group.len() <= Limit::WindowsPerGroup.max());
        if group.len() > 1 {
            self.groups.push(group);
        } else {
            self.scaled.retain(|scaled| !group.contains(scaled));
        }
    }
}

#[cfg(test)]
mod tests;
