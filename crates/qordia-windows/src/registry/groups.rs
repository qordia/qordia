//! The groups of windows that are snapped together, as the windows of the registry come and go.

use qordia_core::InstanceId;

use super::{Lifecycle, Window, WindowRegistry};
use crate::WindowError;
use crate::arrangement::{Arrangement, Places};
use crate::event::{DragEnd, WindowState};
use crate::geometry::Corner;
use crate::monitor::{Monitor, bring_back, own_place, pixels};

/// How far from its frame a window goes that leaves it, in logical pixels: enough to see the title bars of
/// both.
const APART: u32 = 32;

impl WindowRegistry {
    /// Which windows are snapped together.
    #[must_use]
    pub const fn arrangement(&self) -> &Arrangement {
        &self.arrangement
    }

    /// The user ended their drag of the window of `instance`, or of its edge, as `end` says: it and its
    /// group join the windows they touch, or it leaves its group, or it and those that share its frame are
    /// tabs of another, as [`Arrangement::merge`] has it.
    ///
    /// # Errors
    ///
    /// [`WindowError`] unless it and that other are open and show, or if that has no room. Nothing changes then.
    pub fn dragged(
        &mut self,
        instance: &InstanceId,
        end: &DragEnd,
        monitors: &[Monitor],
    ) -> Result<(), WindowError> {
        match end {
            DragEnd::LetGo { shown, scaled } => {
                let places = self.places(shown);
                self.arrangement.join_touched(instance, &places, monitors);
                self.arrangement.scale_by(scaled);
            }
            DragEnd::Freed => self.arrangement.leave(instance),
            DragEnd::Onto { window, index } => {
                self.check_tabs(instance, window)?;
                self.arrangement.merge(instance, window, *index)?;
            }
            DragEnd::Nothing => {}
        }
        Ok(())
    }

    /// The user sent the window of `instance` to that of `to`. It leaves its own group and joins that one's,
    /// however little of an edge they share.
    pub fn snapped(&mut self, instance: &InstanceId, to: &InstanceId) {
        self.arrangement.move_to(instance, to);
    }

    /// The group of `instance` is as large as on the monitor of that one now, as an app moved it there.
    pub fn scale_by(&mut self, instance: &InstanceId) {
        self.arrangement.scale_by(instance);
    }

    /// Has no window be snapped to another any more.
    pub fn part(&mut self) {
        self.arrangement.part();
    }

    /// Makes the window of `instance` a tab of the frame of `onto`, as [`Arrangement::tab`] does.
    ///
    /// # Errors
    ///
    /// [`WindowError`] unless both are open and neither is hidden, or if the frame has as many tabs as it may.
    pub fn tab(
        &mut self,
        instance: &InstanceId,
        onto: &InstanceId,
        index: Option<usize>,
    ) -> Result<(), WindowError> {
        self.check_tabs(instance, onto)?;
        Ok(self.arrangement.tab(instance, onto, index)?)
    }

    /// Checks that the windows of `instance` and `onto` are open, and neither is hidden.
    fn check_tabs(&self, instance: &InstanceId, onto: &InstanceId) -> Result<(), WindowError> {
        for one in [instance, onto] {
            self.window(one)?;
            self.check_shows(one)?;
        }
        Ok(())
    }

    /// Takes the window of `instance` out of the frame it shares, if it does.
    pub fn untab(&mut self, instance: &InstanceId) {
        self.arrangement.untab(instance);
    }

    /// Brings the window of `instance` to the front of the frame it shares, if it does.
    pub fn show(&mut self, instance: &InstanceId) {
        self.arrangement.show(instance);
    }

    /// Has no window share its frame with another any more.
    pub fn unshare(&mut self) {
        self.arrangement.unshare();
    }

    /// Makes `windows` tabs of one frame, as [`Arrangement::share`] does. They may still be opening.
    pub fn share(&mut self, windows: &[InstanceId], shown: Option<&InstanceId>) {
        let ours = windows.iter();
        let ours = ours.filter(|instance| self.windows.contains_key(*instance));
        let ours: Vec<InstanceId> = ours.cloned().collect();
        self.arrangement.share(&ours, shown);
    }

    /// Looks at every group, with its windows still at `places`, as [`Arrangement::settle`] does.
    pub fn settle(&mut self, places: &Places) {
        self.arrangement.settle(places);
    }

    /// Makes `windows` a group, as a layout has them. They may still be opening.
    pub fn join(&mut self, windows: impl IntoIterator<Item = InstanceId>) {
        let ours = windows.into_iter();
        let ours = ours.filter(|instance| self.windows.contains_key(instance));
        self.arrangement.join(ours);
    }

    /// Notes whether the window of `instance` is hidden, also while it is still opening. A hidden one belongs
    /// with no other: it leaves the frame it shares, or its group.
    pub fn hide(&mut self, instance: &InstanceId, hidden: bool) {
        if let Some(entry) = self.windows.get_mut(instance) {
            entry.hidden = hidden;
            if hidden {
                self.arrangement.remove(instance);
            }
        }
    }

    /// Whether the window of `instance` is hidden.
    #[must_use]
    pub fn is_hidden(&self, instance: &InstanceId) -> bool {
        (self.windows.get(instance)).is_some_and(|entry| entry.hidden)
    }

    /// Checks that the window of `instance` is not hidden.
    ///
    /// # Errors
    ///
    /// [`WindowError::Hidden`] if it is.
    pub fn check_shows(&self, instance: &InstanceId) -> Result<(), WindowError> {
        if self.is_hidden(instance) {
            Err(WindowError::Hidden(instance.clone()))
        } else {
            Ok(())
        }
    }

    /// Where those of `shown` are that are at their own places, each frame once, less any that hid since.
    fn places(&self, shown: &[InstanceId]) -> Places {
        let shown = shown.iter().map(|one| self.arrangement.known_as(one));
        let place = |instance: &InstanceId| {
            let entry = self.windows.get(instance).filter(|entry| !entry.hidden)?;
            match entry.state {
                Lifecycle::Open(state) if !state.is_away() => Some((instance.clone(), state.seen)),
                _ => None,
            }
        };
        shown.filter_map(place).collect()
    }
}

impl Window {
    /// Where its top left corner goes as it leaves the frame it shares, so that the user sees both and can
    /// reach it on one of `monitors`.
    #[must_use]
    pub fn apart(&self, monitors: &[Monitor]) -> Corner {
        let own = own_place(self, monitors);
        let (corner, size) = own.map_or(self.own, |(_, corner, size)| (corner, size));
        let by = pixels(APART, corner.dpi);
        let corner = Corner {
            x: corner.x.saturating_add_unsigned(by),
            y: corner.y.saturating_add_unsigned(by),
            ..corner
        };
        let there = WindowState {
            corner,
            size,
            maximised: false,
            ..self.state
        };
        bring_back(&there, monitors).unwrap_or(corner)
    }
}
