//! `WindowHost` over Tauri: builds, places and closes app and module windows.

use std::sync::Arc;

use qordia_core::{InstanceId, lock};
#[cfg(windows)]
use qordia_types::placed_window_v1::PlacedWindow;
#[cfg(windows)]
use qordia_windows::{Area, Arrangement, Out, Placement, Snapping, Tabbing};
use qordia_windows::{
    DeskText, Frame, HostError, Kind, Monitor, Question, Size, Spot, StoppedText, Strip,
    TitleButton, WindowHost, WindowLook, WindowSpec,
};
use tauri::{AppHandle, LogicalSize, Manager, Runtime, WebviewWindow};

use crate::brand;
use crate::edges;
use crate::environment::answered;
use crate::frame;
use crate::making::make;
use crate::remaking::rebuild;
use crate::reports::{News, Reports};
use crate::screen::{monitors, put};
use crate::seen::{app_of, seen};
#[cfg(not(windows))]
use crate::showing::opened;
use crate::showing::{Hidden, hide, show_all, show_quietly};
use crate::sign_in::{SIGN_IN, raise};
use crate::strip_page;
use crate::webview::page_address;
use crate::{page_of, window_of};
#[cfg(windows)]
use crate::{snapping, steady, tabs};

/// Opens app windows as Tauri webview windows.
#[derive(Debug)]
pub struct TauriWindowHost<R: Runtime> {
    app: AppHandle<R>,
}

impl<R: Runtime> TauriWindowHost<R> {
    /// A host for `app`'s windows. The plugin reports on them to the
    /// `Arc<qordia_runtime::Runtime>` the app manages.
    #[must_use]
    pub const fn new(app: AppHandle<R>) -> Self {
        Self { app }
    }

    /// Has the window that the user sees the page of `instance` in do something.
    fn tell<T>(
        &self,
        instance: &InstanceId,
        request: impl FnOnce(&WebviewWindow<R>) -> tauri::Result<T>,
    ) -> Result<T, HostError> {
        carry_out(seen(&self.app, instance), instance, request)
    }

    /// As [`Self::tell`], once the main thread has done what it was given before: that may be to put the page
    /// of `instance` in another window.
    fn tell_next(
        &self,
        instance: &InstanceId,
        request: impl FnOnce(&WebviewWindow<R>) -> tauri::Result<()> + Send + 'static,
    ) -> Result<(), HostError> {
        let (app, instance) = (self.app.clone(), instance.clone());
        let done = answered(|answer| {
            self.app.run_on_main_thread(move || {
                let done = carry_out(seen(&app, &instance), &instance, request);
                answer.send(done).ok();
            })
        });
        done.map_err(HostError::Failed)?
    }

    /// Has the window of `instance` itself do something, which is about its page.
    fn tell_own(
        &self,
        instance: &InstanceId,
        request: impl FnOnce(&WebviewWindow<R>) -> tauri::Result<()>,
    ) -> Result<(), HostError> {
        carry_out(window_of(&self.app, instance), instance, request)
    }

    fn close_own(&self, instance: &InstanceId) -> Result<(), HostError> {
        if self.app.state::<Arc<Reports>>().close_rebuilt(instance) {
            return Ok(());
        }
        // A module's window hides when asked to close, so it is destroyed instead.
        self.tell_own(instance, |window| match page_of(window.label()) {
            Some((Kind::Module, _)) => window.destroy(),
            _ => window.close(),
        })
    }
}

/// Shows `window`, that of the app instance `instance`, as [`WindowHost::show`] has it.
fn show_app<R: Runtime>(window: &WebviewWindow<R>, instance: &InstanceId) -> tauri::Result<()> {
    #[cfg(windows)]
    tabs::no_tab(window, instance)?;
    #[cfg(not(windows))]
    opened(window)?;
    // Where the user sees it was not known while it was hidden.
    let reports = window.state::<Arc<Reports>>();
    reports.add(instance.clone(), News::Changed);
    Ok(())
}

/// Does `request` with `window`, that of `instance`.
fn carry_out<R: Runtime, T>(
    window: Option<WebviewWindow<R>>,
    instance: &InstanceId,
    request: impl FnOnce(&WebviewWindow<R>) -> tauri::Result<T>,
) -> Result<T, HostError> {
    let window = window.ok_or_else(|| HostError::NoSuchWindow(instance.clone()))?;
    request(&window).map_err(|error| HostError::Failed(error.to_string()))
}

impl<R: Runtime> WindowHost for TauriWindowHost<R> {
    fn open(&self, spec: WindowSpec) -> Result<(), HostError> {
        let page = page_address(&spec)?;
        let app = self.app.clone();
        // Building a webview inside an event handler deadlocks on Windows, and the build
        // blocks until the event loop has made the window: build on a blocking worker.
        tauri::async_runtime::spawn_blocking(move || make(&app, spec, page));
        Ok(())
    }

    fn close(&self, instance: &InstanceId) -> Result<(), HostError> {
        #[cfg(windows)]
        tabs::closing(&self.app, core::slice::from_ref(instance));
        self.close_own(instance)
    }

    #[cfg(windows)]
    fn close_all(&self, instances: &[InstanceId]) {
        // All of them before the first closes, as the last tab of a frame would show by itself.
        tabs::closing(&self.app, instances);
        for instance in instances {
            let _no_window = self.close_own(instance);
        }
    }

    fn move_to(&self, instance: &InstanceId, spot: Spot) -> Result<(), HostError> {
        edges::let_go(&self.app, instance);
        #[cfg(windows)]
        steady::give_up(&self.app, instance);
        self.tell_next(instance, move |window| put(window, spot))
    }

    fn reserve(&self, instance: &InstanceId, strip: Option<Strip>) -> Result<(), HostError> {
        if !self.keeps_edges() {
            return Ok(());
        }
        self.tell(instance, |window| {
            edges::want(&self.app, instance, strip);
            let (window, instance) = (window.clone(), instance.clone());
            // On the main thread, which owns the window, as the shell expects.
            let apply = move || edges::apply(&window, &instance);
            self.app.run_on_main_thread(apply)
        })
    }

    fn snaps(&self) -> bool {
        cfg!(windows)
    }

    #[cfg(windows)]
    fn snap(&self, how: Option<Snapping>) {
        snapping::snap(&self.app, how);
    }

    #[cfg(windows)]
    fn set_tabs(&self, how: Option<Tabbing>) {
        tabs::set_tabs(&self.app, how);
    }

    #[cfg(windows)]
    fn arrange(&self, arrangement: &Arrangement, out: Option<(&InstanceId, Out)>) {
        tabs::arrange(&self.app, arrangement, out);
    }

    #[cfg(windows)]
    fn lay_out(&self, windows: &[(InstanceId, Area)]) -> Result<(), HostError> {
        let laid = snapping::lay_out(&self.app, windows);
        laid.map_err(|error| HostError::Failed(error.to_string()))
    }

    fn report_now(&self, windows: &[InstanceId]) {
        self.app.state::<Arc<Reports>>().add_and_wait(windows);
    }

    fn blocks_capture(&self) -> bool {
        cfg!(windows)
    }

    fn keeps_edges(&self) -> bool {
        cfg!(windows)
    }

    fn monitors(&self) -> Vec<Monitor> {
        monitors(&self.app)
            .inspect_err(|error| tracing::warn!(%error, "cannot list the monitors"))
            .unwrap_or_default()
    }

    fn resize(&self, instance: &InstanceId, size: Size) -> Result<(), HostError> {
        edges::let_go(&self.app, instance);
        #[cfg(windows)]
        steady::uncut(&self.app, instance);
        self.tell_next(instance, move |window| {
            let height = size.height() + strip_page::height_in(window);
            window.set_size(LogicalSize::new(size.width(), height))
        })
    }

    #[cfg(windows)]
    fn place(
        &self,
        instance: &InstanceId,
        placement: &Placement,
    ) -> Result<PlacedWindow, HostError> {
        edges::let_go(&self.app, instance);
        self.tell(instance, |window| {
            steady::place(window, instance, placement.clone())
        })
    }

    #[cfg(windows)]
    fn settled(&self, instance: &InstanceId) -> Result<(), HostError> {
        steady::settle(&self.app, instance);
        Ok(())
    }

    fn focus(&self, instance: &InstanceId) -> Result<(), HostError> {
        #[cfg(windows)]
        tabs::wants_keyboard(&self.app, instance);
        self.tell_next(instance, |window| {
            // tao gives the keyboard only to a window it counts shown, and not to one shown
            // quietly. A hidden window stays hidden.
            if window.is_visible()? {
                window.show()?;
            }
            window.unminimize()?;
            window.set_focus()
        })
    }

    fn press(&self, instance: &InstanceId, button: TitleButton) -> Result<(), HostError> {
        self.tell_next(instance, move |window| match button {
            TitleButton::Minimise => window.minimize(),
            TitleButton::Restore if window.is_minimized()? => window.unminimize(),
            // Its page ends that itself.
            _ if window.is_fullscreen()? => Ok(()),
            TitleButton::Maximise => window.maximize(),
            TitleButton::Restore => window.unmaximize(),
        })?;
        // On macOS nothing tells of a window that is minimised or comes back.
        #[cfg(target_os = "macos")]
        self.app
            .state::<Arc<Reports>>()
            .add(instance.clone(), News::Changed);
        Ok(())
    }

    fn show(&self, instance: &InstanceId, shown: bool) -> Result<(), HostError> {
        // Its own window: a tab that hides leaves its frame to the others.
        self.tell_own(instance, |window| {
            let is_app = app_of(window.label()).is_some();
            if is_app {
                self.app.state::<Hidden>().note(instance, !shown);
            }
            match (shown, is_app) {
                (true, true) => show_app(window, instance),
                (true, false) => show_quietly(window),
                (false, _) => {
                    // The picture of a window does not hide with it.
                    #[cfg(windows)]
                    steady::give_up(&self.app, instance);
                    hide(window)
                }
            }
        })
    }

    fn reload(&self, instance: &InstanceId) -> Result<(), HostError> {
        self.tell_own(instance, WebviewWindow::reload)
    }

    fn rebuild(&self, spec: WindowSpec, stopped: Option<StoppedText>) -> Result<(), HostError> {
        rebuild(&self.app, spec, stopped.as_ref())
    }

    fn ask(&self, instance: &InstanceId, question: Question) -> Result<(), HostError> {
        self.tell(instance, |window| {
            let (window, instance) = (window.clone(), instance.clone());
            // The dialog waits for the user, so it has a thread of its own.
            tauri::async_runtime::spawn_blocking(move || {
                let yes = crate::dialogs::answers(&window, question);
                let reports = window.state::<Arc<Reports>>();
                reports.add(instance, News::Answered(yes));
            });
            Ok(())
        })
    }

    fn retitle(&self, instance: &InstanceId, title: &str) -> Result<(), HostError> {
        self.tell(instance, |window| window.set_title(title))
    }

    fn dress(&self, instance: &InstanceId, look: WindowLook) -> Result<(), HostError> {
        self.tell_own(instance, |window| {
            frame::dress(window, instance, look)?;
            #[cfg(windows)]
            tabs::dressed(&self.app, instance)?;
            Ok(())
        })
    }

    fn show_apps(&self, shown: bool) {
        lock(&self.app.state::<Hidden>().0).all = !shown;
        if shown {
            edges::look_later(&self.app);
        }
        let app = self.app.clone();
        // There, no window begins or ends to show the pages of others in the meantime.
        let done = self.app.run_on_main_thread(move || show_all(&app));
        if let Err(error) = done {
            tracing::warn!(%error, "cannot show or hide the windows of apps");
        }
    }

    fn show_sign_in(&self, shown: bool) {
        if let Some(page) = self.app.get_webview_window(SIGN_IN) {
            // It reloads to show the session as it is now.
            let done = if shown { page.reload() } else { page.close() };
            if let Err(error) = done {
                tracing::warn!(%error, "cannot reload or close the sign-in page");
            }
        }
        if shown {
            raise(&self.app);
        }
    }

    fn raise_sign_in(&self) {
        raise(&self.app);
    }

    fn show_splash(&self, shown: bool) {
        brand::show_splash(&self.app, shown);
    }

    fn set_frame(&self, frame: Frame) {
        frame::set_frame(&self.app, frame);
    }

    fn set_tray_icon(&self, png: Option<Vec<u8>>) {
        crate::tray::set_tray_icon(&self.app, png);
    }

    fn set_text(&self, text: DeskText) {
        crate::tray::set_text(&self.app, text);
    }

    fn theme_file_url(&self, file: &str) -> Option<String> {
        crate::theme::theme_file_url(file)
    }

    fn quit(&self) {
        self.app.exit(0);
    }
}
