//! The marks of windows that agents changed: their titles name the agent, until their user next goes
//! to them.

use core::time::Duration;
use std::collections::BTreeMap;

use qordia_core::{AppId, InstanceId, Timestamp, lock};

use super::Runtime;
use super::agents::CHANGED;

/// How long a window keeps its mark though it gets the keyboard: an agent may have brought it to the
/// front, or closed the one before it.
const KEEPS_MARK: Duration = Duration::from_secs(3);

/// Which agent changed a window last, and when it was marked.
pub(super) struct Mark {
    by: AppId,
    since: Timestamp,
}

/// The marks of app windows, open or opening. Held only to read or write them.
pub(super) type Marks = BTreeMap<InstanceId, Mark>;

impl Runtime {
    /// The agent `by` changed the window of `instance`, if it is an app's: marks it, once it is open,
    /// unless it has the mark.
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
            self.show_mark(instance);
        }
    }

    /// Shows the mark of the window of `instance`, which is open, if it has one, as if it were new:
    /// the window may have opened just now, or been made again.
    pub(super) fn show_mark(&self, instance: &InstanceId) {
        if self.registry().window(instance).is_err() {
            return;
        }
        let mut marks = lock(&self.marks);
        let Some(mark) = marks.get_mut(instance) else {
            return;
        };
        mark.since = self.ports.clock.now();
        let by = mark.by.clone();
        drop(marks);
        self.retitle_window(instance, Some(&by));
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
        self.retitle_window(instance, None);
    }

    /// Titles the window of `instance` as its app's, changed by the agent `by` if there is one.
    fn retitle_window(&self, instance: &InstanceId, by: Option<&AppId>) {
        let Ok(app) = self.app_of(instance) else {
            return;
        };
        let agent = by.and_then(|by| self.any_app(by).ok());
        let title = match agent {
            Some(agent) => {
                let values = [("title", app.title.as_str()), ("agent", &agent.title)];
                self.texts().phrase(CHANGED, &values)
            }
            None => app.title.clone(),
        };
        let marked = self.ports.host.mark(instance, &title, agent.is_some());
        if let Err(error) = marked {
            tracing::warn!(%instance, %error, "cannot mark a window that an agent changed");
        }
    }
}
