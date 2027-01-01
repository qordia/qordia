//! Slots: screens of the desk that a module shows in place of the runtime's own. A module that
//! shows `sign-in` or `splash` runs only in a window the desk opens while the slot is due and
//! closes after; should that window not open, or close, the runtime's own screen shows instead
//! until the next session. The `empty-workspace` module's own window shows while the user's
//! workspace has no app window open.

use std::collections::BTreeMap;

use qordia_core::InstanceId;
use qordia_modules::{Slot, shown_alone};
use qordia_permissions::Principal;
use qordia_types::ModuleInfo;

use super::Runtime;
use super::modules::{module_info, of};

/// The window of a slot a module shows on its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum SlotWindow {
    /// The one the desk opened for it, opening or open.
    Open(InstanceId),
    /// None: it did not open, or closed while the slot was due, so the runtime's own screen
    /// shows until the next session.
    Failed,
}

/// How the runtime's own screen for a slot changes.
#[derive(Clone, Copy)]
pub(super) enum Own {
    /// It shows as things are now.
    Show,
    /// It comes to the front as it is, so a sign-in under way goes on.
    Raise,
    /// It closes.
    Hide,
}

impl Runtime {
    /// Shows the screen of `slot`: the window of the module that shows it, at the front and
    /// opened if need be, else the runtime's own, as `how` says. A headless desk shows none.
    pub(super) fn show_screen(&self, slot: Slot, how: Own) {
        if !self.kind.headless && !self.show_slot(slot) {
            self.own_screen(slot, how);
        }
    }

    /// Closes the screen of `slot`.
    pub(super) fn hide_screen(&self, slot: Slot) {
        if !self.close_slot(slot) {
            self.own_screen(slot, Own::Hide);
        }
    }

    fn own_screen(&self, slot: Slot, how: Own) {
        let host = &self.ports.host;
        match (slot, how) {
            (Slot::SignIn, Own::Show) => host.show_sign_in(true),
            (Slot::SignIn, Own::Raise) => host.raise_sign_in(),
            (Slot::SignIn, Own::Hide) => host.show_sign_in(false),
            (Slot::Splash, Own::Show | Own::Raise) => host.show_splash(true),
            (Slot::Splash, Own::Hide) => host.show_splash(false),
            (Slot::EmptyWorkspace, _) => {}
        }
    }

    /// Shows the window of the module that shows `slot` on its own, at the front, opening it if
    /// need be. False when no module fills `slot`, or its window failed this session or cannot
    /// open, so the runtime's own screen is to show.
    fn show_slot(&self, slot: Slot) -> bool {
        debug_assert!(shown_alone(slot), "the desk opens no window for {slot}");
        let modules = &self.admitted().modules;
        let Some(loaded) = modules.slot(slot) else {
            return false;
        };
        let window = self.module_windows().slots.get(&slot).cloned();
        match window {
            Some(SlotWindow::Failed) => false,
            Some(SlotWindow::Open(instance)) => {
                self.raise_slot(&instance);
                true
            }
            None => match self.open_module(loaded, Some(slot)) {
                Ok(()) => true,
                Err(error) => {
                    let module = &loaded.module.id;
                    tracing::warn!(%module, %slot, %error, "cannot open a module's window for a slot");
                    self.module_windows().slots.insert(slot, SlotWindow::Failed);
                    false
                }
            },
        }
    }

    /// Closes the window the desk opened for `slot`. False when none is open for it.
    fn close_slot(&self, slot: Slot) -> bool {
        let mut windows = self.module_windows();
        let Some(SlotWindow::Open(instance)) = windows.slots.get(&slot).cloned() else {
            return false;
        };
        windows.slots.remove(&slot);
        windows.registry.close(&instance);
        drop(windows);
        self.close_windows(core::slice::from_ref(&instance));
        true
    }

    /// Shows the window the desk opened for a slot, at the front, once it exists.
    pub(super) fn raise_slot(&self, instance: &InstanceId) {
        if self.module_windows().registry.window(instance).is_err() {
            return;
        }
        let shown = self.show_module(instance, true);
        if let Err(error) = shown.and_then(|()| self.ports.host.focus(instance)) {
            tracing::warn!(%instance, %error, "cannot show a module's window for a slot");
        }
    }

    /// The window the desk opened for `slot` did not open, or closed while the slot was due.
    pub(super) fn slot_gone(&self, slot: Slot) {
        tracing::warn!(%slot, "the module's window for the slot is gone, so the runtime's own screen shows");
        self.own_screen(slot, Own::Show);
    }

    /// `current_module`: the module whose page `me` is, if `who` is a module, with the slot the
    /// desk opened the page for.
    pub(super) fn current_module(&self, me: &InstanceId, who: Principal<'_>) -> Option<ModuleInfo> {
        let loaded = of(who)?;
        let slot = slot_of(&self.module_windows().slots, me);
        Some(ModuleInfo {
            slot,
            ..module_info(loaded, &self.texts())
        })
    }

    /// Shows the `empty-workspace` module's window once the user's workspace has no app window
    /// open, and hides it once one opens: only when that changes, so the module may hide or show
    /// its window itself in between. Not while the layout opens or windows open or close. While
    /// the desk is locked it notes whether to show the window, for when it is not.
    pub(super) fn check_empty(&self) {
        let modules = &self.admitted().modules;
        let Some(loaded) = modules.slot(Slot::EmptyWorkspace) else {
            return;
        };
        if self.owner().is_none() || !self.is_layout_open() {
            return;
        }
        let empty = {
            let registry = self.registry();
            if !registry.is_settled() {
                return;
            }
            registry.is_empty()
        };
        let app = loaded.module.id.app_id();
        let mut windows = self.module_windows();
        if windows.empty == Some(empty) {
            return;
        }
        let registry = &windows.registry;
        let open = |i: &InstanceId| !registry.closes(i) && registry.window(i).is_ok();
        let found = registry
            .instances()
            .find(|(i, each)| *each == app && open(i));
        let Some(instance) = found.map(|(instance, _)| instance.clone()) else {
            return;
        };
        windows.empty = Some(empty);
        drop(windows);
        if let Err(error) = self.show_window(&instance, empty, false) {
            tracing::warn!(%instance, %error, "cannot show or hide the empty workspace's window");
        }
    }

    /// Shows the window of `instance` again if it is the `empty-workspace` module's, hidden as its
    /// page started again, and the workspace is empty.
    pub(super) fn check_empty_again(&self, instance: &InstanceId) {
        let modules = &self.admitted().modules;
        let shows = modules.slot(Slot::EmptyWorkspace);
        let whose = self.module_of(instance);
        if shows.is_some_and(|shows| whose.is_some_and(|it| it.module.id == shows.module.id)) {
            self.module_windows().empty = None;
            self.check_empty();
        }
    }
}

/// The slot whose window is `instance`, among the windows of `slots`.
pub(super) fn slot_of(slots: &BTreeMap<Slot, SlotWindow>, instance: &InstanceId) -> Option<Slot> {
    let found = slots
        .iter()
        .find(|(_, window)| matches!(window, SlotWindow::Open(open) if open == instance));
    found.map(|(slot, _)| *slot)
}
