//! Windows that apps hide, which leaves their pages as they are.

use qordia_core::{InstanceId, lock};
use qordia_types::windows_v1::WindowEventType;

use super::Runtime;
use crate::error::RuntimeError;

impl Runtime {
    /// Shows the window of `instance`, an app's, or hides it. One that hides leaves the frame it shares, or
    /// its group.
    pub(in crate::runtime) fn show_app(
        &self,
        instance: &InstanceId,
        shown: bool,
    ) -> Result<(), RuntimeError> {
        if self.registry().is_hidden(instance) != shown {
            return Ok(());
        }
        if shown {
            self.ports.host.show(instance, true)?;
            self.registry().hide(instance, false);
        } else {
            self.hide_app(instance)?;
            self.recheck_keyboard();
        }
        self.tell_of(instance, WindowEventType::WindowStateChanged);
        Ok(())
    }

    /// Shows the window of `instance`, if it is hidden, as the window `me` asks to have it in front. An agent
    /// shows none, however it asks.
    pub(in crate::runtime) fn show_for(
        &self,
        me: &InstanceId,
        instance: &InstanceId,
    ) -> Result<(), RuntimeError> {
        if self.agent_of(me).is_some() {
            self.registry().check_shows(instance)?;
        }
        self.show_app(instance, true)
    }

    fn hide_app(&self, instance: &InstanceId) -> Result<(), RuntimeError> {
        let mut grouping = lock(&self.grouping);
        let (beside, tabs, _) = self.belongs_with(instance);
        if !beside.is_empty() || !tabs.is_empty() {
            grouping.is_free()?;
        }
        // Before its page comes back from a frame, which would show it.
        self.ports.host.show(instance, false)?;
        self.registry().hide(instance, true);
        self.rearranged(&mut grouping, instance);
        Ok(())
    }
}
