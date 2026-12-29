//! Windows that share a frame, each a tab of it.

use std::collections::BTreeSet;

use qordia_core::{CoreError, InstanceId, Limit};

use super::Arrangement;

/// The windows that share a frame: two or more, and [`Limit::TabsPerFrame`] at most.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tabs {
    windows: Vec<InstanceId>,
    shown: InstanceId,
    known_as: InstanceId,
}

impl Tabs {
    /// The windows, in the order of their tabs.
    #[must_use]
    pub fn windows(&self) -> &[InstanceId] {
        &self.windows
    }

    /// The one in front.
    #[must_use]
    pub const fn shown(&self) -> &InstanceId {
        &self.shown
    }

    /// The one that the groups know the frame by, whichever is in front.
    #[must_use]
    pub const fn known_as(&self) -> &InstanceId {
        &self.known_as
    }
}

impl Arrangement {
    /// The frames that windows share.
    #[must_use]
    pub fn frames(&self) -> &[Tabs] {
        &self.frames
    }

    /// The tabs of the frame that `instance` shares.
    #[must_use]
    pub fn tabs(&self, instance: &InstanceId) -> Option<&Tabs> {
        let mut frames = self.frames.iter();
        frames.find(|tabs| tabs.windows.contains(instance))
    }

    /// The window that the groups know the frame of `instance` by: `instance` itself, unless it shares one.
    #[must_use]
    pub fn known_as<'a>(&'a self, instance: &'a InstanceId) -> &'a InstanceId {
        self.tabs(instance).map_or(instance, |tabs| &tabs.known_as)
    }

    /// The window in front in the frame of `instance`: `instance` itself, unless it shares one.
    #[must_use]
    pub fn front<'a>(&'a self, instance: &'a InstanceId) -> &'a InstanceId {
        self.tabs(instance).map_or(instance, |tabs| &tabs.shown)
    }

    /// Every window whose frame is in the group of that of `instance`, but not those that share its own.
    pub fn beside<'a>(&'a self, instance: &'a InstanceId) -> impl Iterator<Item = &'a InstanceId> {
        self.others(instance).flat_map(|other| self.sharing(other))
    }

    /// The windows that share the frame of `instance`, itself among them, in the order of their tabs.
    #[must_use]
    pub fn sharing<'a>(&'a self, instance: &'a InstanceId) -> &'a [InstanceId] {
        let alone = core::slice::from_ref(instance);
        self.tabs(instance).map_or(alone, Tabs::windows)
    }

    /// The windows that have others beside them, or that share a frame with others or in another order,
    /// than in `before`.
    #[must_use]
    pub fn changed_from(&self, before: &Self) -> BTreeSet<InstanceId> {
        self.told_apart(before, |arrangement, instance| {
            let beside: BTreeSet<&InstanceId> = arrangement.beside(instance).collect();
            (beside, arrangement.sharing(instance))
        })
    }

    /// The windows that came to the front of their frame since `before`, or went behind another.
    #[must_use]
    pub fn turned_from(&self, before: &Self) -> BTreeSet<InstanceId> {
        self.told_apart(before, |arrangement, instance| {
            arrangement.front(instance) == instance
        })
    }

    /// The windows in a group or a frame, here or in `before`, of which `what` is not the same in both.
    fn told_apart<'a, T: PartialEq>(
        &'a self,
        before: &'a Self,
        what: impl Fn(&'a Self, &'a InstanceId) -> T,
    ) -> BTreeSet<InstanceId> {
        let grouped = before.groups.iter().chain(&self.groups).flatten();
        let frames = before.frames.iter().chain(&self.frames);
        let all: BTreeSet<&InstanceId> = grouped.chain(frames.flat_map(Tabs::windows)).collect();
        let apart = all.into_iter();
        let apart = apart.filter(|instance| what(before, instance) != what(self, instance));
        apart.cloned().collect()
    }

    /// Makes `instance` a tab of the frame of `onto`, in front, at `index` or last. It leaves the frame and
    /// the group that it was in. One that has that frame already changes its place there.
    ///
    /// # Errors
    ///
    /// [`CoreError::LimitExceeded`] if the frame has as many tabs as it may. Nothing changes then.
    pub fn tab(
        &mut self,
        instance: &InstanceId,
        onto: &InstanceId,
        index: Option<usize>,
    ) -> Result<(), CoreError> {
        if !self.sharing(onto).contains(instance) {
            Limit::TabsPerFrame.check(self.sharing(onto).len() + 1)?;
            self.remove(instance);
        }
        let mut tabs = self.take_tabs(onto);
        tabs.windows.retain(|other| other != instance);
        let last = tabs.windows.len();
        let index = index.map_or(last, |index| index.min(last));
        tabs.windows.insert(index, instance.clone());
        tabs.shown = instance.clone();
        self.keep_tabs(tabs);
        Ok(())
    }

    /// Whether the frame of `onto` has room for `instance` and those that share its frame.
    ///
    /// # Errors
    ///
    /// [`CoreError::LimitExceeded`] if it would have more tabs than it may.
    pub fn check_room(&self, instance: &InstanceId, onto: &InstanceId) -> Result<(), CoreError> {
        Limit::TabsPerFrame.check(self.sharing(onto).len() + self.sharing(instance).len())
    }

    /// Makes `instance` and those that share its frame tabs of the frame of `onto`, at `index` or last, as
    /// [`Self::tab`] does. They keep their order, and the one of them that was in front.
    ///
    /// # Errors
    ///
    /// As [`Self::check_room`]. Nothing changes then.
    pub fn merge(
        &mut self,
        instance: &InstanceId,
        onto: &InstanceId,
        index: Option<usize>,
    ) -> Result<(), CoreError> {
        if self.sharing(onto).contains(instance) {
            return Ok(());
        }
        self.check_room(instance, onto)?;
        let (coming, shown) = (
            self.sharing(instance).to_vec(),
            self.front(instance).clone(),
        );
        for (nth, window) in coming.iter().enumerate() {
            self.tab(window, onto, index.map(|index| index + nth))?;
        }
        self.show(&shown);
        Ok(())
    }

    /// Takes `instance` out of the frame it shares, and so out of the group of that. The one after it comes
    /// to the front if it was there, or else the one before.
    pub fn untab(&mut self, instance: &InstanceId) {
        let mut tabs = self.take_tabs(instance);
        let mut before = tabs.windows.iter();
        let index = before.position(|other| other == instance).unwrap_or(0);
        tabs.windows.retain(|other| other != instance);
        let next = tabs.windows.get(index).or_else(|| tabs.windows.last());
        let Some(next) = next.cloned() else {
            return;
        };
        if tabs.known_as == *instance {
            self.know_as(instance, &next);
            tabs.known_as = next.clone();
        }
        if tabs.shown == *instance {
            tabs.shown = next;
        }
        self.keep_tabs(tabs);
    }

    /// Brings `instance` to the front of the frame it shares.
    pub fn show(&mut self, instance: &InstanceId) {
        let mut frames = self.frames.iter_mut();
        if let Some(tabs) = frames.find(|tabs| tabs.windows.contains(instance)) {
            instance.clone_into(&mut tabs.shown);
        }
    }

    /// Makes `windows` tabs of one frame, with `shown` in front, or the first if it is none of them, as a
    /// layout has them. Those over the limit keep a frame of their own.
    pub fn share(&mut self, windows: &[InstanceId], shown: Option<&InstanceId>) {
        let Some((first, others)) = windows.split_first() else {
            return;
        };
        for other in others {
            if self.tab(other, first, None).is_err() {
                break;
            }
        }
        let shown = shown.filter(|shown| self.sharing(first).contains(shown));
        self.show(shown.unwrap_or(first));
    }

    /// Takes every window out of the frame it shares. The one that a group knows a frame by stays in it.
    pub fn unshare(&mut self) {
        self.frames.clear();
    }

    /// The window of `instance` is gone, and with it its tab and its place in a group.
    pub fn remove(&mut self, instance: &InstanceId) {
        self.untab(instance);
        self.leave(instance);
    }

    /// The groups know a frame by the window `new` from now on, and no longer by `old`.
    fn know_as(&mut self, old: &InstanceId, new: &InstanceId) {
        for windows in self.groups.iter_mut().chain([&mut self.scaled]) {
            if windows.remove(old) {
                windows.insert(new.clone());
            }
        }
    }

    /// The tabs of the frame of `instance`, which is no longer here, or it alone.
    fn take_tabs(&mut self, instance: &InstanceId) -> Tabs {
        let mut frames = self.frames.iter();
        let at = frames.position(|tabs| tabs.windows.contains(instance));
        at.map_or_else(
            || Tabs {
                windows: vec![instance.clone()],
                shown: instance.clone(),
                known_as: instance.clone(),
            },
            |at| self.frames.swap_remove(at),
        )
    }

    /// Keeps the frame of `tabs`, unless it is of one window.
    fn keep_tabs(&mut self, tabs: Tabs) {
        debug_assert!(tabs.windows.len() <= Limit::TabsPerFrame.max());
        debug_assert!(tabs.windows.contains(&tabs.shown) && tabs.windows.contains(&tabs.known_as));
        if tabs.windows.len() > 1 {
            self.frames.push(tabs);
        }
    }
}

#[cfg(test)]
mod tests;
