//! Showing and hiding windows, and finding them among the system's.

use std::sync::Mutex;

use qordia_core::lock;
use tauri::{Manager, Runtime, WebviewWindow};

use crate::edges;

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
