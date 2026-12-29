//! `WindowHost` over Tauri: builds, places and closes app and module windows.

use std::sync::Arc;

use qordia_core::{InstanceId, lock};
#[cfg(windows)]
use qordia_types::placed_window_v1::PlacedWindow;
use qordia_windows::{
    Area, Corner, DeskText, Frame, HostError, Keyboard, Kind, Monitor, Position, Question, Size,
    Spot, StoppedText, Strip, TitleButton, WindowHost, WindowLook, WindowSpec,
};
#[cfg(windows)]
use qordia_windows::{Arrangement, Placement, Snapping};
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, PhysicalPosition, PhysicalSize, Runtime,
    WebviewWindow,
};

use crate::brand;
use crate::edges;
use crate::frame;
use crate::making::build;
use crate::remaking::rebuild;
use crate::reports::{News, Reports};
use crate::seen::{all_seen, seen};
use crate::showing::{Hidden, hide, show_quietly};
use crate::sign_in::{SIGN_IN, raise};
use crate::webview::page_address;
use crate::{page_of, window_label, window_of};
#[cfg(windows)]
use crate::{snapping, steady};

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

    /// Has the window of `instance` itself do something, which is about its page.
    fn tell_own(
        &self,
        instance: &InstanceId,
        request: impl FnOnce(&WebviewWindow<R>) -> tauri::Result<()>,
    ) -> Result<(), HostError> {
        carry_out(window_of(&self.app, instance), instance, request)
    }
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
        tauri::async_runtime::spawn_blocking(move || {
            let built = build(&app, &spec, page, spec.keyboard == Keyboard::AtOnce);
            let label = window_label(spec.kind, &spec.key, &spec.instance);
            let reports = app.state::<Arc<Reports>>();
            let Err(reason) = built else {
                reports.add(spec.instance, News::Opened);
                return;
            };
            // Before the window reports that it closed, which does not say why.
            reports.add(spec.instance, News::OpenFailed(reason));
            if let Some(window) = app.get_webview_window(&label) {
                window.destroy().ok();
            }
        });
        Ok(())
    }

    fn close(&self, instance: &InstanceId) -> Result<(), HostError> {
        if self.app.state::<Arc<Reports>>().close_rebuilt(instance) {
            return Ok(());
        }
        // A module's window hides when asked to close, so it is destroyed instead.
        self.tell_own(instance, |window| match page_of(window.label()) {
            Some((Kind::Module, _)) => window.destroy(),
            _ => window.close(),
        })
    }

    fn move_to(&self, instance: &InstanceId, spot: Spot) -> Result<(), HostError> {
        edges::let_go(&self.app, instance);
        #[cfg(windows)]
        steady::give_up(&self.app, instance);
        self.tell(instance, |window| put(window, spot))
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
    fn arrange(&self, arrangement: &Arrangement, _out: Option<(&InstanceId, Spot)>) {
        snapping::arrange(&self.app, arrangement);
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
        let size = LogicalSize::new(size.width(), size.height());
        edges::let_go(&self.app, instance);
        #[cfg(windows)]
        steady::uncut(&self.app, instance);
        self.tell(instance, |window| window.set_size(size))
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
        self.tell(instance, |window| {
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
        self.tell(instance, |window| match button {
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
        self.tell(instance, |window| {
            if shown {
                return show_quietly(window);
            }
            // The picture of a window does not hide with it.
            #[cfg(windows)]
            steady::give_up(&self.app, instance);
            hide(window)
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
        self.tell(instance, |window| frame::dress(window, instance, look))
    }

    fn show_apps(&self, shown: bool) {
        let hidden = self.app.state::<Hidden>();
        let mut hidden = lock(&hidden.0);
        *hidden = !shown;
        if shown {
            edges::look_later(&self.app);
        }
        // Modules' windows show only when their modules want them shown, and the desk's own pages
        // when it shows them.
        for (instance, window) in all_seen(&self.app) {
            let done = if shown { window.show() } else { window.hide() };
            if let Err(error) = done {
                tracing::warn!(%instance, %error, "cannot show or hide a window");
            }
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

/// Moves `window` to `spot` at the size it has. Windows scales a window that reaches a monitor of
/// another scale, frame and all, which would take a pixel or two from its page each time.
pub(crate) fn put<R: Runtime>(window: &WebviewWindow<R>, spot: Spot) -> tauri::Result<()> {
    let scale = window.scale_factor()?;
    let size = window.inner_size()?.to_logical::<f64>(scale);
    window.set_position(position(spot))?;
    let rescaled = (window.scale_factor()? - scale).abs() >= f64::EPSILON;
    // One that is not at its own size, as minimised, keeps the size the system gives it.
    if !rescaled || window.is_minimized()? || window.is_maximized()? || window.is_fullscreen()? {
        return Ok(());
    }
    window.set_size(size)
}

fn position(spot: Spot) -> tauri::Position {
    match spot {
        Spot::Position(Position { x, y }) => LogicalPosition::new(x, y).into(),
        Spot::Corner(Corner { x, y, .. }) => PhysicalPosition::new(x, y).into(),
    }
}

/// The monitors, with the primary one first.
pub(crate) fn monitors<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Vec<Monitor>> {
    let mut monitors = app.available_monitors()?;
    // The primary one is at the origin.
    monitors.sort_by_key(|monitor| *monitor.position() != PhysicalPosition::new(0, 0));
    Ok(monitors.iter().map(monitor).collect())
}

/// The area at `at`, `size` large.
pub(crate) const fn area(at: PhysicalPosition<i32>, size: PhysicalSize<u32>) -> Area {
    Area {
        x: at.x,
        y: at.y,
        width: size.width,
        height: size.height,
    }
}

pub(crate) fn monitor(monitor: &tauri::Monitor) -> Monitor {
    let work = monitor.work_area();
    Monitor {
        name: monitor.name().cloned(),
        area: area(*monitor.position(), *monitor.size()),
        work: area(work.position, work.size),
        dpi: dpi(monitor.scale_factor()),
    }
}

/// The pixels per inch of something scaled by `factor`.
pub(crate) fn dpi(factor: f64) -> u32 {
    LogicalSize::new(96, 96).to_physical(factor).width
}
