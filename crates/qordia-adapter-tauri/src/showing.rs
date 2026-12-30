//! Showing and hiding windows, and finding them among the system's.

use std::sync::Mutex;

use qordia_core::lock;
use tauri::{AppHandle, Manager, Runtime, WebviewWindow};
#[cfg(windows)]
use winsafe::HWND;

use crate::edges;
use crate::seen::all_seen;

/// Whether the windows of apps are hidden, held while they are shown or hidden.
#[derive(Default)]
pub(crate) struct Hidden(pub(crate) Mutex<bool>);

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

/// Shows the windows that the user sees the pages of apps in, or hides them. Modules' windows show only when
/// their modules want them shown, and the desk's own pages when it shows them.
pub(crate) fn show_all<R: Runtime>(app: &AppHandle<R>, shown: bool) {
    for (instance, window) in all_seen(app) {
        let done = if shown { window.show() } else { window.hide() };
        if let Err(error) = done {
            tracing::warn!(%instance, %error, "cannot show or hide a window");
        }
    }
}

/// Shows `window`, an app's, unless those are hidden, and leaves the keyboard where it is. For the main
/// thread. tao counts it shown, as it does not one of [`show_quietly`].
#[cfg(windows)]
pub(crate) fn show_unless_hidden<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<()> {
    let hidden = window.state::<Hidden>();
    let hidden = lock(&hidden.0);
    if *hidden || window.is_visible()? {
        return Ok(());
    }
    if window.is_maximized()? {
        edges::look_later(window.app_handle());
    }
    qordia_sys_windows::quietly(|| window.show()).map_err(refused)?
}

/// The handle of `window`, if it is still there.
#[cfg(windows)]
pub(crate) fn hwnd_of<R: Runtime>(window: &WebviewWindow<R>) -> Option<HWND> {
    handle(window).ok().flatten()
}

/// Why the system refused, as an error of Tauri's.
#[cfg(windows)]
pub(crate) fn refused(error: impl core::error::Error + Send + Sync + 'static) -> tauri::Error {
    std::io::Error::other(error).into()
}

/// Shows `window` and leaves the keyboard where it is. tao gives the keyboard to each window it
/// shows, so on Windows the system shows it, and tao counts it hidden until `WindowHost::focus`.
pub(crate) fn show_quietly<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<()> {
    if window.is_maximized()? {
        edges::look_later(window.app_handle());
    }
    #[cfg(windows)]
    if system_show(window, winsafe::co::SW::SHOWNOACTIVATE)? {
        return Ok(());
    }
    window.show()
}

/// Maximises `window` and leaves the keyboard where it is. The system gives it to each window it
/// maximises, so there it goes back to the window that had it.
pub(crate) fn maximise_quietly<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<()> {
    #[cfg(windows)]
    let before = winsafe::HWND::GetForegroundWindow();
    window.maximize()?;
    // Asking whether it is waits until it is.
    #[cfg(windows)]
    if window.is_maximized()?
        && let Some(before) = before
    {
        before.SetForegroundWindow();
    }
    Ok(())
}

/// Hides `window`, whether tao or the system showed it.
pub(crate) fn hide<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<()> {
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
    let Some(hwnd) = handle(window)? else {
        return Ok(false);
    };
    // It answers whether the window was visible before.
    let _was = hwnd.ShowWindow(command);
    Ok(true)
}

/// The system's window of `window`, as [`system_handle`] has it.
#[cfg(windows)]
pub(crate) fn handle<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<Option<HWND>> {
    Ok(system_handle(window.hwnd()?.0))
}

/// The same of `window`, which the event loop has just made.
#[cfg(windows)]
pub(crate) fn made_handle<R: Runtime>(window: &tauri::Window<R>) -> Option<HWND> {
    window.hwnd().ok().and_then(|ours| system_handle(ours.0))
}

/// The window that tao's handle `ours` names, or none when the system has no such window, as in tests.
#[cfg(windows)]
pub(crate) fn system_handle(ours: *mut core::ffi::c_void) -> Option<HWND> {
    qordia_sys_windows::window(ours.addr())
}
