//! Windows of apps that meet each other as the user drags them, and that stay together once they do, on
//! Windows (ADR 0030). Which belong together, the runtime says. Everything here but [`snap`],
//! [`arrange`] and [`lay_out`] is for the main thread, which owns the windows.

mod dragging;
mod naming;
mod placing;

use std::collections::BTreeSet;
use std::sync::Mutex;

use qordia_core::{InstanceId, lock};
use qordia_sys_windows::is_arranged;
use qordia_windows::{Area, Arrangement, Kind, SnapMenu, Snapping, WindowState};
use tauri::{AppHandle, Manager, Runtime, WebviewWindow};
use winsafe::{HWND, HwndPlace, POINT, SIZE, co};

use crate::{page_of, showing, window_of};

pub(crate) use dragging::window_ready;
pub(crate) use naming::others_by_title;
pub(crate) use placing::seen;

/// What the adapter knows of windows that belong together.
#[derive(Default)]
pub(crate) struct Together {
    /// How windows snap together, if they do.
    how: Mutex<Option<Snapping>>,
    /// As the runtime said last. Held only to read or write it.
    arrangement: Mutex<Arrangement>,
    /// The windows that were minimised at their last change, or are to be with their group.
    minimised: Mutex<BTreeSet<InstanceId>>,
}

impl Together {
    fn others(&self, instance: &InstanceId) -> Vec<InstanceId> {
        lock(&self.arrangement).others(instance).cloned().collect()
    }
}

/// `WindowHost::snap`. A drag under way goes on as it began.
pub(crate) fn snap<R: Runtime>(app: &AppHandle<R>, how: Option<Snapping>) {
    *lock(&app.state::<Together>().how) = how;
}

/// What the system menu of an app's window has to snap it to others, if windows do.
pub(crate) fn menu<R: Runtime>(app: &AppHandle<R>) -> Option<SnapMenu> {
    let together = app.state::<Together>();
    let how = lock(&together.how);
    how.as_ref().map(|how| how.menu.clone())
}

/// Whether the window of `instance` is snapped to others.
pub(crate) fn is_in_group<R: Runtime>(app: &AppHandle<R>, instance: &InstanceId) -> bool {
    !app.state::<Together>().others(instance).is_empty()
}

/// `WindowHost::arrange`.
pub(crate) fn arrange<R: Runtime>(app: &AppHandle<R>, arrangement: &Arrangement) {
    let together = app.state::<Together>();
    arrangement.clone_into(&mut lock(&together.arrangement));
}

/// `WindowHost::lay_out`.
pub(crate) fn lay_out<R: Runtime>(
    app: &AppHandle<R>,
    windows: &[(InstanceId, Area)],
) -> tauri::Result<()> {
    let (desk, windows) = (app.clone(), windows.to_vec());
    app.run_on_main_thread(move || {
        let shown = windows.iter().filter_map(|(instance, area)| {
            Some((at_own_place(&window_of(&desk, instance)?)?, *area))
        });
        let shown: Vec<(HWND, Area)> = shown.collect();
        placing::put(shown.iter().map(|(hwnd, area)| (hwnd, *area)));
    })
}

fn handle<R: Runtime>(window: &WebviewWindow<R>) -> Option<HWND> {
    showing::handle(window).ok().flatten()
}

/// The window of an app that the user sees at its own place.
struct Shown<R: Runtime> {
    instance: InstanceId,
    window: WebviewWindow<R>,
    hwnd: HWND,
    state: WindowState,
}

impl<R: Runtime> Shown<R> {
    /// Whether it can be of a group. One that the system has snapped cannot: it gets its own size back as
    /// the user drags it.
    fn may_join(&self) -> bool {
        !is_arranged(self.hwnd.ptr().addr())
    }
}

/// The windows of apps that the user sees at their own places.
fn all_shown<R: Runtime>(app: &AppHandle<R>) -> impl Iterator<Item = Shown<R>> {
    let windows = app.webview_windows().into_iter();
    windows.filter_map(|(label, window)| {
        let (_, instance) = page_of(&label).filter(|(kind, _)| *kind == Kind::App)?;
        let (hwnd, state) = dragging::shown(&window).filter(|(_, state)| !state.is_away())?;
        Some(Shown {
            instance,
            window,
            hwnd,
            state,
        })
    })
}

/// `window`, unless it is minimised, maximised or full screen.
fn at_own_place<R: Runtime>(window: &WebviewWindow<R>) -> Option<HWND> {
    let hwnd = handle(window)?;
    let is_away = hwnd.IsIconic() || hwnd.IsZoomed() || window.is_fullscreen().unwrap_or(false);
    (!is_away).then_some(hwnd)
}

/// `window`, of `instance`, has another place or size: if it was minimised, or is back from that, so are
/// the others of its group.
pub(crate) fn changed<R: Runtime>(window: &WebviewWindow<R>, instance: &InstanceId) {
    let app = window.app_handle();
    let together = app.state::<Together>();
    let is_minimised = window.is_minimized().unwrap_or(false);
    let mut minimised = lock(&together.minimised);
    if minimised.contains(instance) == is_minimised {
        return;
    }
    // Less those that are still opening.
    let others = together.others(instance).into_iter();
    let others = others.filter_map(|other| Some((window_of(app, &other)?, other)));
    let others: Vec<(WebviewWindow<R>, InstanceId)> = others.collect();
    // Before they are, as each comes here for itself.
    for instance in others.iter().map(|(_, other)| other).chain([instance]) {
        if is_minimised {
            minimised.insert(instance.clone());
        } else {
            minimised.remove(instance);
        }
    }
    drop(minimised);
    for (window, instance) in &others {
        if let Err(error) = follow(window, is_minimised) {
            tracing::warn!(%instance, %error, "a window does not follow its group");
        }
    }
    // Each that came back took the keyboard.
    if !is_minimised
        && !others.is_empty()
        && let Some(hwnd) = handle(window)
    {
        hwnd.SetForegroundWindow();
    }
}

/// Minimises `window`, or has it back, unless the desk hides it.
fn follow<R: Runtime>(window: &WebviewWindow<R>, minimised: bool) -> tauri::Result<()> {
    if !window.is_visible()? || window.is_minimized()? == minimised {
        return Ok(());
    }
    if minimised {
        window.minimize()
    } else {
        window.unminimize()
    }
}

/// The window of `instance` came to the front: brings the others of its group up behind it.
pub(crate) fn raise_others<R: Runtime>(app: &AppHandle<R>, instance: &InstanceId) {
    let find = |instance: &InstanceId| {
        at_own_place(&window_of(app, instance)?).filter(HWND::IsWindowVisible)
    };
    let others = app.state::<Together>().others(instance);
    for other in others.iter().filter_map(find) {
        let Some(front) = find(instance) else {
            return;
        };
        let stays = co::SWP::NOMOVE | co::SWP::NOSIZE | co::SWP::NOACTIVATE;
        let (at, size) = (POINT::default(), SIZE::default());
        // One that has just gone needs no raising.
        let _raised = other.SetWindowPos(HwndPlace::Hwnd(front), at, size, stays);
    }
}

/// The window of `instance` is gone.
pub(crate) fn gone<R: Runtime>(app: &AppHandle<R>, instance: &InstanceId) {
    let together = app.state::<Together>();
    lock(&together.minimised).remove(instance);
}
