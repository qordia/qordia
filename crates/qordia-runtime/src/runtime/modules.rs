//! Module windows: one for each of the desk's modules while someone is signed in. Each starts
//! hidden and shows when its module asks, hides while the desk is locked, and closes once the
//! user has signed out. A window keeps the edge of the screen its module asks for only while it
//! shows. They have a registry of their own, so apps never see them. A module that shows a slot
//! on its own runs only in the windows the desk opens for it (see `runtime/slots.rs`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::MutexGuard;

use qordia_core::{AppId, InstanceId, lock};
use qordia_modules::{Loaded, ModuleId, Slot};
use qordia_permissions::Principal;
use qordia_types::ModuleInfo;
use qordia_types::choice_requested_v1::ChoiceApp;
use qordia_types::monitor_v1 as wire;
use qordia_types::windows_v1::WindowEventType;
use qordia_windows::{Change, Content, HostEvent, Kind, Size, Style, WindowRegistry, WindowSpec};

use super::Runtime;
use super::slots::{SlotWindow, slot_of};
use super::texts::Texts;
use crate::error::RuntimeError;
use crate::reloading::Changed;

/// The module windows, opening, open or closing, and those their modules want shown.
#[derive(Default)]
pub(super) struct ModuleWindows {
    pub(super) registry: WindowRegistry,
    shown: BTreeSet<InstanceId>,
    /// The windows of the slots modules show on their own, by slot.
    pub(super) slots: BTreeMap<Slot, SlotWindow>,
    /// Whether the user's workspace had no app window open when the desk last looked, so the
    /// `empty-workspace` module's window shows or hides only when that changes.
    pub(super) empty: Option<bool>,
}

impl Runtime {
    /// Opens a window for each module, for a new session. Nothing of the session before stays:
    /// the module windows still open close.
    pub(super) fn open_modules(&self) {
        self.close_modules();
        for loaded in self.admitted().modules.session_modules() {
            if let Err(error) = self.open_module(loaded, None) {
                let module = &loaded.module.id;
                tracing::warn!(%module, %error, "cannot open a module's window");
            }
        }
    }

    /// Opens a window for the module `loaded`, for `slot` if one is given.
    pub(super) fn open_module(
        &self,
        loaded: &Loaded,
        slot: Option<Slot>,
    ) -> Result<(), RuntimeError> {
        let app = loaded.module.id.app_id();
        let instance = {
            let mut windows = self.module_windows();
            let instance = windows.registry.reserve(app, &*self.ports.ids)?;
            if let Some(slot) = slot {
                windows
                    .slots
                    .insert(slot, SlotWindow::Open(instance.clone()));
            }
            instance
        };
        let asked = (self.ports.host).open(self.module_spec(loaded, instance.clone()));
        if asked.is_err() {
            // A refused request gets no report from the host, so free its place here.
            self.module_windows().registry.release(&instance)?;
        }
        Ok(asked?)
    }

    /// The window of `loaded`, as `instance`. The host makes its page, which runs the module's
    /// script.
    pub(super) fn module_spec(&self, loaded: &Loaded, instance: InstanceId) -> WindowSpec {
        let module = &loaded.module;
        let window = module.window;
        WindowSpec {
            kind: Kind::Module,
            app: module.id.app_id().clone(),
            instance,
            key: module.id.key().clone(),
            title: self.texts().module_title(loaded),
            content: Content::Bundle {
                path: "/".to_owned(),
            },
            storage: self.storage(None),
            protection: self.protection_of(Principal::Module(loaded)),
            copy_notice: self.copy_notice(Principal::Module(loaded)),
            spot: None,
            size: window.map_or(Size::DEFAULT, |window| window.size),
            resizable: window.is_none_or(|window| window.resizable),
            focusable: window.is_none_or(|window| window.focusable),
            style: window.map_or(Style::NORMAL, |window| window.style),
            theme: self.page_theme(),
            translucent: self.translucent(),
        }
    }

    /// Shows the module windows their modules want shown, or hides them while nobody may use
    /// the desk.
    pub(super) fn show_modules(&self, usable: bool) {
        let shown: Vec<InstanceId> = self.module_windows().shown.iter().cloned().collect();
        for instance in &shown {
            if let Err(error) = self.show_module(instance, usable) {
                tracing::warn!(%instance, %error, "cannot show or hide a module's window");
            }
        }
    }

    /// Closes every module's window but those the desk opened for slots. The next pages, of the
    /// next user, are given their strings afresh.
    pub(super) fn close_modules(&self) {
        let mut windows = self.module_windows();
        windows.shown.clear();
        windows.empty = None;
        windows
            .slots
            .retain(|_, window| *window != SlotWindow::Failed);
        let instances = windows.registry.instances().map(|(each, _)| each.clone());
        let closing: Vec<InstanceId> = instances
            .filter(|each| slot_of(&windows.slots, each).is_none())
            .collect();
        for instance in &closing {
            windows.registry.close(instance);
        }
        drop(windows);
        *lock(&self.given_locales) = None;
        self.edges_gone(&closing);
        self.close_windows(&closing);
    }

    /// `show_window`: the module whose window `me` is shows or hides it. While nobody may use
    /// the desk, it only notes whether to show it, for when someone may, and not the focus. The
    /// desk shows a window it opened for a slot when the slot is due, so its page or the user
    /// may only hide it.
    pub(super) fn show_window(
        &self,
        me: &InstanceId,
        shown: bool,
        focus: bool,
    ) -> Result<(), RuntimeError> {
        let mut windows = self.module_windows();
        if windows.registry.closes(me) {
            return Ok(());
        }
        if slot_of(&windows.slots, me).is_some() {
            drop(windows);
            if !shown {
                self.show_module(me, false)?;
            }
            return Ok(());
        }
        if shown {
            windows.shown.insert(me.clone());
        } else {
            windows.shown.remove(me);
        }
        drop(windows);
        if !shown {
            self.recheck_keyboard();
        }
        if self.viewer().is_err() {
            return Ok(());
        }
        self.show_module(me, shown)?;
        if shown && focus {
            self.ports.host.focus(me)?;
        }
        Ok(())
    }

    /// On a desk started with `--dev`, loads the window of each module whose script or manifest
    /// has changed on disk again.
    pub(super) fn reload_modules(&self) {
        let Some(reloading) = &self.reloading else {
            return;
        };
        // A module's page cannot start while nobody may use the desk, so changes wait till then.
        if self.user().is_err() {
            return;
        }
        for Changed {
            module,
            main,
            manifest,
        } in reloading.changed()
        {
            if manifest {
                tracing::warn!(%module, "a module's manifest changed: start the desk again to apply it");
                let detail = format!("{module}: its manifest applies once the desk starts again");
                self.record(None, "module.changed", &detail);
            }
            if main {
                self.reload_module(&module);
            }
        }
    }

    /// Loads each window of `module` again.
    fn reload_module(&self, module: &ModuleId) {
        for instance in self.module_instances(|loaded| &loaded.module.id == module) {
            match self.load_module_again(&instance) {
                Ok(()) => {
                    tracing::info!(%module, %instance, "reloading a module's window, as it changed");
                    self.record(Some(&instance), "module.reloaded", module.as_str());
                }
                Err(error) => tracing::warn!(%instance, %error, "cannot reload a module's window"),
            }
        }
    }

    /// Loads the page of the module window `instance` again. It starts hidden, as any page of a
    /// module does, unless the desk shows its window for a slot.
    pub(super) fn load_module_again(&self, instance: &InstanceId) -> Result<(), RuntimeError> {
        self.hide_module(instance)?;
        self.ports.host.reload(instance)?;
        self.check_empty_again(instance);
        Ok(())
    }

    /// Hides the module window `instance`, as its page starts again, unless the desk shows it for a
    /// slot.
    pub(super) fn hide_module(&self, instance: &InstanceId) -> Result<(), RuntimeError> {
        if slot_of(&self.module_windows().slots, instance).is_some() {
            return Ok(());
        }
        self.show_window(instance, false, false)
    }

    /// The module whose window `instance` is, if it is a module's.
    pub(super) fn module_of(&self, instance: &InstanceId) -> Option<&Loaded> {
        let windows = self.module_windows();
        let app = windows.registry.app_of(instance)?;
        self.module_by(app)
    }

    /// The windows of the modules that `picks` accepts, except those closing.
    pub(super) fn module_instances(&self, picks: impl Fn(&Loaded) -> bool) -> Vec<InstanceId> {
        let windows = self.module_windows();
        let registry = &windows.registry;
        let open = registry
            .instances()
            .filter(|(instance, _)| !registry.closes(instance));
        let picked = open.filter(|(_, app)| self.module_by(app).is_some_and(&picks));
        picked.map(|(instance, _)| instance.clone()).collect()
    }

    /// The app id FDC3 knows the window of `instance` by: its module's id, or its app's.
    pub(super) fn fdc3_app_of(&self, instance: &InstanceId) -> Result<AppId, RuntimeError> {
        Ok(self.owner_of(instance)?.app_id().clone())
    }

    /// The page of `instance` has gone: it loads another page, or its window closed. What it
    /// waits for, answers or handles as a module stops; see [`Runtime::choices_left`],
    /// [`Runtime::listen_notifications`], [`Runtime::commands_left`] and
    /// [`Runtime::interceptors_left`].
    pub fn page_left(&self, instance: &InstanceId) {
        self.listen_notifications(instance, false);
        self.choices_left(instance);
        self.commands_left(instance);
        self.interceptors_left(instance);
        self.edge_left(instance);
    }

    /// The module or app whose window `instance` is, opening or open.
    pub(super) fn owner_of(&self, instance: &InstanceId) -> Result<Principal<'_>, RuntimeError> {
        match self.module_of(instance) {
            Some(loaded) => Ok(Principal::Module(loaded)),
            None => Ok(Principal::App(self.app_of(instance)?)),
        }
    }

    /// Applies a host report about a module's window. False when it is about another window.
    /// A module whose window has closed or never opened stays down until the next sign-in.
    ///
    /// # Errors
    ///
    /// [`RuntimeError::Window`] for a report that cannot be, which changes nothing.
    pub(super) fn on_module_event(&self, event: &HostEvent) -> Result<bool, RuntimeError> {
        let instance = event.instance();
        let mut windows = self.module_windows();
        if windows.registry.app_of(instance).is_none() {
            return Ok(false);
        }
        if matches!(event, HostEvent::CloseRequested(_)) {
            drop(windows);
            // As when its module closes it, so the module goes on.
            self.show_window(instance, false, false)?;
            self.choices_closed(instance);
            return Ok(true);
        }
        let over = windows.registry.closes(instance);
        let change = windows.registry.apply(event)?;
        let gone = matches!(
            change,
            Change::Failed(_) | Change::Event(WindowEventType::AppClosed, _)
        );
        let slot = slot_of(&windows.slots, instance);
        if gone {
            windows.shown.remove(instance);
            if let Some(slot) = slot {
                windows.slots.insert(slot, SlotWindow::Failed);
            }
        }
        drop(windows);
        if gone {
            self.edges_gone([instance]);
        }
        if let HostEvent::OpenFailed { reason, .. } = event {
            tracing::warn!(%instance, %reason, "a module's window did not open");
        }
        if matches!(change, Change::Event(WindowEventType::AppLaunched, _)) {
            self.check_capture(instance);
        }
        match change {
            Change::Event(WindowEventType::AppLaunched, _) if over => {
                self.close_windows(core::slice::from_ref(instance));
            }
            Change::Event(WindowEventType::AppLaunched, _) if slot.is_some() => {
                self.raise_slot(instance);
            }
            _ if gone => self.fdc3_gone(instance),
            _ => {}
        }
        if let (true, Some(slot)) = (gone, slot) {
            self.slot_gone(slot);
        }
        Ok(true)
    }

    /// Whether the window of `instance` is a module's, which its module shows.
    pub(super) fn module_shows(&self, instance: &InstanceId) -> bool {
        self.module_windows().shown.contains(instance)
    }

    /// The monitors as the module window `me` sees them, at its own scale, or at the primary
    /// monitor's until it has opened.
    pub(super) fn monitors_seen_by(&self, me: &InstanceId) -> Vec<wire::Monitor> {
        let monitors = self.monitors_now();
        let opened = self.module_windows().registry.window(me).ok();
        let primary = monitors.first().map(|monitor| monitor.dpi);
        let Some(dpi) = opened.map(|window| window.state.corner.dpi).or(primary) else {
            return Vec::new();
        };
        monitors
            .iter()
            .map(|monitor| monitor.seen_at(dpi))
            .collect()
    }

    fn module_by(&self, app: &AppId) -> Option<&Loaded> {
        let mut modules = self.all_modules.modules().iter();
        modules.find(|loaded| loaded.module.id.app_id() == app)
    }

    /// The module windows, held only to read or write them, never with the app windows' registry
    /// nor across a call to a port.
    pub(super) fn module_windows(&self) -> MutexGuard<'_, ModuleWindows> {
        lock(&self.module_windows)
    }
}

/// What a module's page learns of its module, titled in `texts`.
pub(super) fn module_info(loaded: &Loaded, texts: &Texts<'_>) -> ModuleInfo {
    let module = &loaded.module;
    ModuleInfo {
        id: module.id.to_string(),
        version: module.version.to_string(),
        title: texts.module_title(loaded),
        permissions: loaded.granted.iter().copied().collect(),
        slot: None,
    }
}

/// The module of `who`, if it is one's page.
pub(super) const fn of(who: Principal<'_>) -> Option<&Loaded> {
    match who {
        Principal::Module(loaded) => Some(loaded),
        Principal::App(_) => None,
    }
}

/// The app or module `who`, as people know it, a module titled in `texts`.
pub(super) fn known_as(who: Principal<'_>, texts: &Texts<'_>) -> ChoiceApp {
    match who {
        Principal::App(app) => ChoiceApp {
            app_id: app.id.to_string(),
            title: app.title.clone(),
        },
        Principal::Module(loaded) => ChoiceApp {
            app_id: loaded.module.id.to_string(),
            title: texts.module_title(loaded),
        },
    }
}
