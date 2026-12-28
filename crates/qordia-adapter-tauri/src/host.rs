//! `WindowHost` over Tauri: builds, places and closes app and module windows.

use std::sync::{Arc, Mutex};

use qordia_core::{InstanceId, lock};
#[cfg(windows)]
use qordia_types::placed_window_v1::PlacedWindow;
#[cfg(windows)]
use qordia_windows::Placement;
use qordia_windows::{
    Area, Corner, DeskText, Frame, HostError, Keyboard, Kind, Monitor, Position, Question, Size,
    Spot, StoppedText, Strip, WindowHost, WindowLook, WindowSpec,
};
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
use crate::sign_in::{SIGN_IN, raise};
#[cfg(windows)]
use crate::steady;
use crate::webview::page_address;
use crate::{page_of, window_label, window_of};

/// Whether the windows of apps are hidden, held while they are shown or hidden.
#[derive(Default)]
pub(crate) struct Hidden(Mutex<bool>);

/// Shows `window`, an app's, unless those are hidden.
pub(crate) fn opened<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<()> {
    let hidden = window.state::<Hidden>();
    let hidden = lock(&hidden.0);
    if *hidden {
        window.hide()
    } else {
        window.show()
    }
}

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

    /// Has the window of `instance` do something.
    fn tell<T>(
        &self,
        instance: &InstanceId,
        request: impl FnOnce(&WebviewWindow<R>) -> tauri::Result<T>,
    ) -> Result<T, HostError> {
        let window = window_of(&self.app, instance);
        let window = window.ok_or_else(|| HostError::NoSuchWindow(instance.clone()))?;
        request(&window).map_err(|error| HostError::Failed(error.to_string()))
    }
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
        self.tell(instance, |window| match page_of(window.label()) {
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
        self.tell(instance, WebviewWindow::reload)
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
        let mut windows = self.app.webview_windows();
        // Modules' windows show only when their modules want them shown, and the desk's own pages
        // when it shows them.
        windows.retain(|label, _| matches!(page_of(label), Some((Kind::App, _))));
        if shown {
            edges::look_later(&self.app);
        }
        for (label, window) in windows {
            let done = if shown { window.show() } else { window.hide() };
            if let Err(error) = done {
                tracing::warn!(label, %error, "cannot show or hide a window");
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

/// Shows `window` and leaves the keyboard where it is. tao gives the keyboard to each window it
/// shows, so on Windows the system shows it, and tao counts it hidden until [`WindowHost::focus`].
fn show_quietly<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<()> {
    if window.is_maximized()? {
        edges::look_later(window.app_handle());
    }
    #[cfg(windows)]
    if system_show(window, winsafe::co::SW::SHOWNOACTIVATE)? {
        return Ok(());
    }
    window.show()
}

/// Hides `window`, whether tao or the system showed it.
fn hide<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<()> {
    window.hide()?;
    #[cfg(windows)]
    system_show(window, winsafe::co::SW::HIDE)?;
    Ok(())
}

/// Has Windows show or hide `window`, as `command` says, and waits until it has. Answers false
/// when the system does not list it, as in tests. tao still counts a window shown this way hidden,
/// and hides it when any of its flags changes: only `focus` and `hide` may change those of a
/// module's window.
#[cfg(windows)]
fn system_show<R: Runtime>(
    window: &WebviewWindow<R>,
    command: winsafe::co::SW,
) -> tauri::Result<bool> {
    let Some(hwnd) = system_handle(window.hwnd()?.0)? else {
        return Ok(false);
    };
    // It answers whether the window was visible before.
    let _was = hwnd.ShowWindow(command);
    Ok(true)
}

/// The system's handle of the window tao's handle `ours` names, or none when the system does not
/// list it, as in tests. It looks for the window among the system's, since making a handle of its
/// own from tao's takes `unsafe`.
#[cfg(windows)]
pub(crate) fn system_handle(ours: *mut core::ffi::c_void) -> tauri::Result<Option<winsafe::HWND>> {
    let mut found = None;
    let listed = winsafe::EnumWindows(|hwnd| {
        let ending = hwnd.ptr() == ours;
        if ending {
            found = Some(hwnd);
        }
        !ending
    });
    // Stopping at the window makes the listing fail, which then does not count.
    if found.is_some() {
        return Ok(found);
    }
    listed
        .map(|()| None)
        .map_err(|error| std::io::Error::other(error).into())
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
fn monitors<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Vec<Monitor>> {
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
