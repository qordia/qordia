//! App windows: opening them, and what the host reports of them, for the apps that may hear of it.

use std::collections::BTreeSet;

use qordia_audit::Event as Audited;
use qordia_core::{AppId, InstanceId, lock};
use qordia_manifest::App;
use qordia_permissions::{Principal, check_window};
use qordia_types::windows_v1::{WindowEvent, WindowEventType, WindowInfo};
use qordia_windows::{Change, HostEvent, MenuPick, Spot, Window};
use qordia_workspace::UserKey;

use super::Runtime;
use super::grouping::Joins;
use super::opening::{Owned, Start};
use crate::error::RuntimeError;
use crate::events::Event;

impl Runtime {
    /// Reserves an instance of `app` and asks the host for its window.
    pub(super) fn launch(&self, app: &AppId, start: Start) -> Result<InstanceId, RuntimeError> {
        let app = self.app(app)?;
        if !app.source.is_web() {
            return Err(RuntimeError::NoWindows(app.id.clone()));
        }
        let instance = self.registry().reserve(&app.id, &*self.ports.ids)?;
        self.open_window(app, &instance, start)?;
        Ok(instance)
    }

    /// Asks the host for the window of `instance`, reserved for `app`, unless the desk runs headless
    /// or is locked, or a layout waits.
    pub(super) fn open_window(
        &self,
        app: &App,
        instance: &InstanceId,
        start: Start,
    ) -> Result<(), RuntimeError> {
        let asked = self.app_spec(app, instance, &start).and_then(|spec| {
            self.opens_windows()?;
            let user = self.user()?;
            if self.is_layout_due() {
                return Err(RuntimeError::Unsettled);
            }
            // Reserved now, so it closes with the others if its user loses it from here on.
            if !self.admitted().has(app) {
                return Err(RuntimeError::UnknownApp(app.id.clone()));
            }
            let owned = Owned {
                route: start.route,
                state: start.state,
                asked: Some(self.ports.clock.now()),
                joins: start.joins.or(spec.tab.then_some(Joins::Frame(None))),
                ..Owned::by(user)
            };
            lock(&self.owned).insert(instance.clone(), owned);
            if let Some(by) = &start.by {
                self.mark_window(instance, by);
            }
            if let Some(Spot::Corner(corner)) = spec.spot {
                self.registry().opens_at(instance, (corner, spec.size));
            }
            Ok(self.ports.host.open(spec)?)
        });
        if asked.is_err() {
            // A refused request gets no report from the host, so free the slot here.
            lock(&self.owned).remove(instance);
            lock(&self.marks).remove(instance);
            self.registry().release(instance)?;
        }
        asked
    }

    /// The open app windows `who` may control.
    pub(super) fn windows_for(&self, who: Principal<'_>) -> Result<Vec<WindowInfo>, RuntimeError> {
        let mine: Vec<Window> = self
            .registry()
            .open_windows()
            .filter(|w| check_window(who, &w.app).is_ok())
            .collect();
        self.window_infos(&mine)
    }

    /// The windows as apps see them, each with its app's user channel. Takes the agent, so the
    /// registry must not be held.
    pub(super) fn window_infos(&self, windows: &[Window]) -> Result<Vec<WindowInfo>, RuntimeError> {
        let agent = self.agent();
        let channels: Vec<Option<String>> = windows
            .iter()
            .map(|w| agent.user_channel(&w.instance).map(str::to_owned))
            .collect();
        drop(agent);
        let described = windows.iter().zip(channels);
        described
            .map(|(window, channel)| self.info(window, channel))
            .collect()
    }

    /// The window as apps see it. `channel` is its app's user channel, which the caller reads
    /// first, with [`Runtime::channel_of`].
    pub(super) fn info(
        &self,
        window: &Window,
        channel: Option<String>,
    ) -> Result<WindowInfo, RuntimeError> {
        let (snapped, tabs, is_in_front) = self.belongs_with(&window.instance);
        Ok(WindowInfo {
            instance_id: window.instance.to_string(),
            app_id: window.app.to_string(),
            title: self.any_app(&window.app)?.title.clone(),
            position: window.state.corner.position().into(),
            size: window.state.size.into(),
            focused: window.state.focused,
            channel,
            snapped,
            tabs,
            shown: is_in_front && !window.state.minimised,
            state: window.state.for_apps(),
        })
    }

    /// The user channel of the app in the window of `instance`. It takes the agent, so never
    /// while the registry is held.
    pub(super) fn channel_of(&self, instance: &InstanceId) -> Option<String> {
        self.agent().user_channel(instance).map(str::to_owned)
    }

    /// Shows that the windows of `instances` are on another user channel, or on none, and tells those
    /// who may control them, and of the programs among them. One still opening does once it opens.
    pub(super) fn channels_changed(&self, instances: &[InstanceId]) {
        for instance in instances {
            self.dress(instance);
            self.tell_of(instance, WindowEventType::WindowChannelChanged);
        }
        if instances.iter().any(|it| self.here(it)) {
            self.programs_changed();
        }
    }

    /// Tells those who may control the window of `instance` that `what` happened to it. If it is still
    /// opening, they hear once it opens.
    pub(super) fn tell_of(&self, instance: &InstanceId, what: WindowEventType) {
        let window = self.registry().window(instance);
        if let Ok(window) = window
            && let Err(error) = self.publish(&[what], &window)
        {
            tracing::warn!(%instance, %what, %error, "cannot tell of a window");
        }
    }

    /// Applies a host report. The apps that may control the window hear of it, calls that
    /// waited for it go on, a window that closed or failed to open leaves the desktop agent,
    /// and the desk has its hotkeys while one of its windows has the keyboard.
    ///
    /// # Errors
    ///
    /// [`RuntimeError::Window`] for a report that contradicts the registry.
    pub fn on_host_event(&self, event: &HostEvent) -> Result<(), RuntimeError> {
        let applied = self.apply(event);
        match event {
            HostEvent::Focused { instance, focused } => self.keyboard_moved(instance, *focused),
            HostEvent::Opened { instance, state } if state.focused => {
                self.keyboard_moved(instance, true);
            }
            HostEvent::Closed(instance) => self.keyboard_moved(instance, false),
            HostEvent::Picked { instance, what } => match what {
                MenuPick::Channel(channel) => self.channel_picked(instance, channel.as_deref()),
                MenuPick::SnapTo { to, side } => self.snap_asked(instance, to, *side),
                MenuPick::LeaveGroup => self.leave_asked(instance),
            },
            HostEvent::TabAsked { instance, what } => self.tab_asked(instance, what),
            HostEvent::NotTab(instance) => self.not_tab(instance),
            HostEvent::Titled { instance, title } => self.page_titled(instance, title.as_ref()),
            HostEvent::DragBegan(_) => self.drag_began(),
            HostEvent::DragEnded { instance, end } => self.drag_ended(instance, end),
            _ => {}
        }
        self.on_page_event(event);
        applied
    }

    fn apply(&self, event: &HostEvent) -> Result<(), RuntimeError> {
        if self.on_module_event(event)? {
            // The empty workspace's window may open after the layout.
            if matches!(event, HostEvent::Opened { .. }) {
                self.check_empty();
            }
            return Ok(());
        }
        let change = self.registry().apply(event)?;
        let opened_or_gone = matches!(
            change,
            Change::Opened(_) | Change::Closed(_) | Change::Failed(_)
        );
        match change {
            Change::Opened(window) => self.app_opened(window)?,
            Change::Changed(what, window) => self.publish(&what, &window)?,
            Change::Closed(window) => {
                let (app, instance) = (&window.app, &window.instance);
                self.ports
                    .audit
                    .record(&Audited::AppClosed(app, instance, None));
                self.gone(instance);
                self.publish(&[WindowEventType::AppClosed], &window)?;
            }
            Change::Failed(instance) => {
                self.gone(&instance);
                let error = match event {
                    HostEvent::OpenFailed { reason, .. } => reason.clone().into(),
                    _ => RuntimeError::NeverOpened,
                };
                tracing::warn!(%instance, %error, "an app's window did not open");
                self.resume(|call| call.instance == instance, &Err(error));
            }
            Change::Ignored => {}
        }
        self.open_next();
        self.check_splash();
        if opened_or_gone {
            self.check_empty();
            self.groups_changed();
        }
        Ok(())
    }

    /// The app of `window` has it open.
    fn app_opened(&self, mut window: Window) -> Result<(), RuntimeError> {
        let instance = window.instance.clone();
        let opened = Audited::AppLaunched(&window.app, &instance, None);
        self.ports.audit.record(&opened);
        self.check_capture(&instance);
        self.dress_new(&instance);
        self.publish(&[WindowEventType::AppLaunched], &window)?;
        self.close_if_over(&instance);
        if let Some(place) = self.join_opened(&instance) {
            // The host has yet to report it.
            (window.state.corner, window.state.size) = place;
        }
        let answer = self.described(&window);
        self.resume(|call| call.instance == instance, &answer);
        Ok(())
    }

    /// The window of `instance` has closed, or never opened.
    fn gone(&self, instance: &InstanceId) {
        lock(&self.owned).remove(instance);
        lock(&self.marks).remove(instance);
        self.fdc3_gone(instance);
    }

    /// Tells every instance whose app or module may control `window` each of `whats` that happened to it.
    fn publish(&self, whats: &[WindowEventType], window: &Window) -> Result<(), RuntimeError> {
        let info = self.info(window, self.channel_of(&window.instance))?;
        let audience = self.audience(|who| {
            check_window(who, &window.app).is_ok() && self.may_hear_of(who, &window.app)
        });
        for what in whats {
            let event = WindowEvent {
                type_: *what,
                window: info.clone(),
            };
            self.announce(&Event::Window(event), &audience);
        }
        Ok(())
    }

    /// Every window of the apps and modules that `picks` accepts, except module windows closing.
    pub(super) fn audience(&self, picks: impl Fn(Principal<'_>) -> bool) -> Vec<InstanceId> {
        let mut audience = self.instances_of(|app| picks(app.into()));
        audience.extend(self.module_instances(|loaded| picks(Principal::Module(loaded))));
        audience
    }

    /// Every instance of the apps that `picks` accepts.
    pub(super) fn instances_of(&self, picks: impl Fn(&App) -> bool) -> Vec<InstanceId> {
        let apps = self.manifest.apps().iter().filter(|app| picks(app));
        let picked: BTreeSet<&AppId> = apps.map(|app| &app.id).collect();
        let registry = self.registry();
        let instances = registry.instances().filter(|(_, app)| picked.contains(app));
        instances.map(|(instance, _)| instance.clone()).collect()
    }

    /// Those of [`Self::audience`] that are `user`'s.
    pub(super) fn windows_of(
        &self,
        user: &UserKey,
        picks: impl Fn(Principal<'_>) -> bool,
    ) -> Vec<InstanceId> {
        let mut instances = self.audience(picks);
        let owned = lock(&self.owned);
        instances.retain(|instance| owned.get(instance).is_some_and(|o| o.user == *user));
        instances
    }
}
