//! The desk's frame on every window: its scheme as the app's theme, which the event loop gives
//! every window and each webview takes from its window; its colours on each title bar and
//! border, where the system lets the desk choose them; and its backdrop behind module windows,
//! whose webviews are clear only while it shows. All are drawn on the event loop, so whoever sets
//! the frame never waits for it.

use std::collections::BTreeSet;
use std::sync::Mutex;

use qordia_core::lock;
use qordia_types::theme_v1::Backdrop;
use qordia_windows::{Frame, FrameColors, Kind, Scheme};
use tauri::window::Color;
use tauri::{AppHandle, Manager, Runtime, Theme, Webview, WebviewWindow, Window};

/// The frame the desk's windows draw, and the labels of those that an agent changed.
#[derive(Default)]
pub(crate) struct DeskFrame(Mutex<(Frame, BTreeSet<String>)>);

impl DeskFrame {
    /// The frame that the window labelled `label` draws: in the colours for agents if one changed it,
    /// where the theme gives those.
    fn of(&self, label: &str) -> Frame {
        let (frame, changed) = &*lock(&self.0);
        let agents = frame.agent_colors.filter(|_| changed.contains(label));
        Frame {
            colors: agents.or(frame.colors),
            ..*frame
        }
    }

    /// Whether an agent changed the window labelled `label`. The lock ends here, as the event loop
    /// may draw the window at once.
    fn set_changed(&self, label: &str, by_agent: bool) {
        let changed = &mut lock(&self.0).1;
        if by_agent {
            changed.insert(label.to_owned());
        } else {
            changed.remove(label);
        }
    }
}

/// Draws every window of `app`, and every window it builds from now on, as `frame`.
pub(crate) fn set_frame<R: Runtime>(app: &AppHandle<R>, frame: Frame) {
    let desk = app.state::<DeskFrame>();
    if core::mem::replace(&mut lock(&desk.0).0, frame) == frame {
        return;
    }
    let handle = app.clone();
    let drawn = app.run_on_main_thread(move || {
        // As it is now: a later call may have changed it since.
        let desk = handle.state::<DeskFrame>();
        let frame = lock(&desk.0).0;
        handle.set_theme(match frame.scheme {
            Scheme::System => None,
            Scheme::Light => Some(Theme::Light),
            Scheme::Dark => Some(Theme::Dark),
        });
        for window in handle.webview_windows().values() {
            let webview: &Webview<R> = window.as_ref();
            draw(&webview.window(), desk.of(window.label()));
            if is_module(window.label()) {
                clear(webview, frame.backdrop);
            }
        }
    });
    if let Err(error) = drawn {
        tracing::warn!(%error, "cannot draw the windows' frames");
    }
}

/// Draws `window`, which the event loop has just built, as the desk's frame is.
pub(crate) fn window_ready<R: Runtime>(window: &Window<R>) {
    let frame = window.state::<DeskFrame>().of(window.label());
    draw(window, frame);
}

/// Draws `window` as one that an agent changed, or as the desk's others.
pub(crate) fn mark<R: Runtime>(window: &WebviewWindow<R>, by_agent: bool) -> tauri::Result<()> {
    window
        .state::<DeskFrame>()
        .set_changed(window.label(), by_agent);
    let webview: &Webview<R> = window.as_ref();
    let window = webview.window();
    window
        .app_handle()
        .clone()
        .run_on_main_thread(move || window_ready(&window))
}

/// The window labelled `label` is gone.
pub(crate) fn gone<R: Runtime>(app: &AppHandle<R>, label: &str) {
    app.state::<DeskFrame>().set_changed(label, false);
}

/// Clears the webview of `window`, a module's that the host has just built, as the desk's frame
/// asks.
pub(crate) fn module_ready<R: Runtime>(window: &WebviewWindow<R>) {
    let backdrop = lock(&window.state::<DeskFrame>().0).0.backdrop;
    clear(window.as_ref(), backdrop);
}

/// Keeps the pages of `window` in the system's scheme, whatever the desk's: those of an app that
/// takes none of its theme. Tauri gives a webview its window's scheme as it is built, and again
/// after each [`tauri::WindowEvent::ThemeChanged`].
#[cfg(windows)]
pub(crate) fn follow_system<R: Runtime>(window: &WebviewWindow<R>) {
    let changed = window.clone();
    window.on_window_event(move |event| {
        if matches!(event, tauri::WindowEvent::ThemeChanged(_)) {
            let window = changed.clone();
            // From another thread, so that it waits for the event loop to finish with this event.
            tauri::async_runtime::spawn(async move { set_system_scheme(&window) });
        }
    });
    set_system_scheme(window);
}

#[cfg(windows)]
fn set_system_scheme<R: Runtime>(window: &WebviewWindow<R>) {
    let label = window.label().to_owned();
    let asked = window.with_webview(move |webview| {
        let set = qordia_sys_windows::follow_system_scheme(&webview.controller());
        if let Err(error) = set {
            tracing::warn!(label, %error, "an app's pages keep the desk's colour scheme");
        }
    });
    if let Err(error) = asked {
        tracing::debug!(label = window.label(), %error, "the window closed");
    }
}

/// Whether the window labelled `label` is a module's.
fn is_module(label: &str) -> bool {
    matches!(crate::page_of(label), Some((Kind::Module, _)))
}

/// Draws `frame` on `window`, and its backdrop if it is a module's window, whose title bar then
/// shows the backdrop rather than the frame's colours.
fn draw<R: Runtime>(window: &Window<R>, frame: Frame) {
    let backdrop = if is_module(window.label()) {
        frame.backdrop
    } else {
        Backdrop::None
    };
    let colors = frame.colors.filter(|_| backdrop == Backdrop::None);
    paint(window, colors, backdrop);
}

/// Colours `window`'s title bar and border, or gives them back to the system with `None`, and
/// puts `backdrop` behind it. Windows before 11 keep their own colours, and those before 11 22H2
/// show no backdrop.
#[cfg(windows)]
fn paint<R: Runtime>(window: &Window<R>, colors: Option<FrameColors>, backdrop: Backdrop) {
    use winsafe::{COLORREF, DwmAttr, co};

    let rgb = |color: qordia_core::Srgb8| COLORREF::from_rgb(color.red, color.green, color.blue);
    let system = COLORREF::from(co::CLR::NONE);
    let attributes = [
        DwmAttr::CaptionColor(colors.map_or(system, |c| rgb(c.background))),
        DwmAttr::TextColor(colors.map_or(system, |c| rgb(c.text))),
        DwmAttr::BorderColor(colors.map_or(system, |c| rgb(c.border))),
        DwmAttr::SystemBackdropType(match backdrop {
            Backdrop::None => co::DWMSBT::NONE,
            Backdrop::Mica => co::DWMSBT::MAINWINDOW,
            Backdrop::Acrylic => co::DWMSBT::TRANSIENTWINDOW,
        }),
    ];
    let painted = window
        .hwnd()
        .and_then(|ours| crate::host::system_handle(ours.0));
    let painted = painted.map_err(|error| error.to_string()).and_then(|hwnd| {
        let Some(hwnd) = hwnd else { return Ok(()) };
        let set = attributes
            .into_iter()
            .try_for_each(|attribute| hwnd.DwmSetWindowAttribute(attribute));
        set.map_err(|error| error.to_string())
    });
    if let Err(error) = painted {
        tracing::debug!(label = window.label(), %error, "the system draws the title bar");
    }
}

/// Makes a module's `webview` clear, for `backdrop` to show through, or opaque as any webview's
/// while there is none, so its window never shows what is behind it.
fn clear<R: Runtime>(webview: &Webview<R>, backdrop: Backdrop) {
    let clear = (backdrop != Backdrop::None).then_some(Color(0, 0, 0, 0));
    if let Err(error) = webview.set_background_color(clear) {
        tracing::debug!(label = webview.label(), %error, "cannot clear the webview");
    }
}

#[cfg(not(windows))]
const fn paint<R: Runtime>(_: &Window<R>, _: Option<FrameColors>, _: Backdrop) {}
