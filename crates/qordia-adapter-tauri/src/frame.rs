//! The desk's frame on every window: its scheme as the app's theme, which the event loop gives
//! every window and each webview takes from its window, and its colours on each title bar and
//! border, where the system lets the desk choose them. Both are drawn on the event loop, so whoever
//! sets the frame never waits for it.

use std::sync::Mutex;

use qordia_core::lock;
use qordia_windows::{Frame, FrameColors, Scheme};
use tauri::{AppHandle, Manager, Runtime, Theme, Window};

/// The frame the desk's windows draw.
#[derive(Default)]
pub(crate) struct DeskFrame(Mutex<Frame>);

/// Draws every window of `app`, and every window it builds from now on, as `frame`.
pub(crate) fn set_frame<R: Runtime>(app: &AppHandle<R>, frame: Frame) {
    let desk = app.state::<DeskFrame>();
    if core::mem::replace(&mut *lock(&desk.0), frame) == frame {
        return;
    }
    let handle = app.clone();
    let drawn = app.run_on_main_thread(move || {
        // As it is now: a later call may have changed it since.
        let frame = *lock(&handle.state::<DeskFrame>().0);
        handle.set_theme(match frame.scheme {
            Scheme::System => None,
            Scheme::Light => Some(Theme::Light),
            Scheme::Dark => Some(Theme::Dark),
        });
        for window in handle.webview_windows().values() {
            color(&window.as_ref().window(), frame.colors);
        }
    });
    if let Err(error) = drawn {
        tracing::warn!(%error, "cannot draw the windows' frames");
    }
}

/// Colours `window`, which the event loop has just built, as the desk's frame is.
pub(crate) fn window_ready<R: Runtime>(window: &Window<R>) {
    let colors = lock(&window.state::<DeskFrame>().0).colors;
    color(window, colors);
}

/// Colours `window`'s title bar and border, or gives them back to the system with `None`.
/// Windows before 11 keep their own.
#[cfg(windows)]
fn color<R: Runtime>(window: &Window<R>, colors: Option<FrameColors>) {
    use winsafe::{COLORREF, co};

    let rgb = |color: qordia_core::Srgb8| COLORREF::from_rgb(color.red, color.green, color.blue);
    let system = COLORREF::from(co::CLR::NONE);
    let attributes = [
        colors.map_or(system, |colors| rgb(colors.background)),
        colors.map_or(system, |colors| rgb(colors.text)),
        colors.map_or(system, |colors| rgb(colors.border)),
    ];
    let colored = window
        .hwnd()
        .and_then(|ours| crate::host::system_handle(ours.0));
    let colored = colored.map_err(|error| error.to_string()).and_then(|hwnd| {
        let Some(hwnd) = hwnd else { return Ok(()) };
        let [caption, text, border] = attributes;
        hwnd.DwmSetWindowAttribute(winsafe::DwmAttr::CaptionColor(caption))
            .and_then(|()| hwnd.DwmSetWindowAttribute(winsafe::DwmAttr::TextColor(text)))
            .and_then(|()| hwnd.DwmSetWindowAttribute(winsafe::DwmAttr::BorderColor(border)))
            .map_err(|error| error.to_string())
    });
    if let Err(error) = colored {
        tracing::debug!(label = window.label(), %error, "the system colours the title bar");
    }
}

#[cfg(not(windows))]
const fn color<R: Runtime>(_: &Window<R>, _: Option<FrameColors>) {}
