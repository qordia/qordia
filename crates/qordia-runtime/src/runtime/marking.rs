//! The marks of windows that agents changed, which [`Runtime::dress`] shows until their user next
//! goes to them.

use core::time::Duration;
use std::collections::BTreeMap;

use qordia_core::{AppId, InstanceId, Timestamp, lock};

use super::Runtime;

/// How long a window keeps its mark though it gets the keyboard: an agent may have brought it to the
/// front, or closed the one before it.
const KEEPS_MARK: Duration = Duration::from_secs(3);

/// Which agent changed a window last, and since when the window shows it.
pub(super) struct Mark {
    by: AppId,
    since: Timestamp,
}

/// The marks of app windows, open or opening. Held only to read or write them.
pub(super) type Marks = BTreeMap<InstanceId, Mark>;

impl Runtime {
    /// The agent `by` changed the window of `instance`, if it is an app's: marks it, unless it has
    /// the mark. One still opening shows it once it is open.
    pub(super) fn mark_window(&self, instance: &InstanceId, by: &AppId) {
        if self.registry().app_of(instance).is_none_or(|app| app == by) {
            return;
        }
        let since = self.ports.clock.now();
        let mark = Mark {
            by: by.clone(),
            since,
        };
        let had = lock(&self.marks).insert(instance.clone(), mark);
        if had.is_none_or(|had| had.by != *by) {
            self.dress(instance);
        }
    }

    /// The window of `instance` has opened, or been made again: dresses it, with its mark, if it has
    /// one, as if that were new.
    pub(super) fn dress_new(&self, instance: &InstanceId) {
        if let Some(mark) = lock(&self.marks).get_mut(instance) {
            mark.since = self.ports.clock.now();
        }
        self.dress(instance);
    }

    /// The window of `instance` has the keyboard, so its user has seen what changed.
    pub(super) fn seen(&self, instance: &InstanceId) {
        let now = self.ports.clock.now();
        let mut marks = lock(&self.marks);
        let Some(mark) = marks.get(instance) else {
            return;
        };
        if now.saturating_since(mark.since) < KEEPS_MARK {
            return;
        }
        marks.remove(instance);
        drop(marks);
        self.dress(instance);
    }

    /// The agent that changed the window of `instance`, until its user has seen it.
    pub(super) fn marked_by(&self, instance: &InstanceId) -> Option<AppId> {
        let marks = lock(&self.marks);
        marks.get(instance).map(|mark| mark.by.clone())
    }
}
