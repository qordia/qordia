//! Strips along an edge of the primary monitor that module windows keep, as app bars of the
//! Windows shell (ADR 0010). Elsewhere no window keeps one. The app bars live on the main thread,
//! which owns the windows, so nothing else touches them while the shell is asked about one. Once a
//! strip is kept or given back, the desk fits its maximised windows that the system has not fitted
//! to the new work area.

use std::collections::BTreeMap;
use std::sync::Mutex;

use qordia_core::{InstanceId, lock};
use qordia_windows::Strip;
#[cfg(not(windows))]
use tauri::WebviewWindow;
use tauri::{AppHandle, Manager, Runtime};

#[cfg(windows)]
use shell::Held;
#[cfg(windows)]
pub(crate) use shell::{apply, area, hold, let_go, look, look_later, rect, set_quietly};

/// The strips the windows are to keep, and the app bars of those that keep one.
#[derive(Default)]
pub(crate) struct Edges {
    /// The strip each window is to keep, as last asked: what `apply` applies, whichever request
    /// runs it (ADR 0010).
    wanted: Mutex<BTreeMap<InstanceId, Strip>>,
    /// The app bar of each window that keeps a strip. Only the main thread holds it.
    #[cfg(windows)]
    bars: Mutex<BTreeMap<InstanceId, Held>>,
    /// When a strip was last kept or given back, or a maximised window shown, until the desk looks
    /// at maximised windows.
    #[cfg(windows)]
    changed: Mutex<Option<std::time::Instant>>,
}

/// No window keeps a strip off Windows.
#[cfg(not(windows))]
pub(crate) const fn apply<R: Runtime>(_: &WebviewWindow<R>, _: &InstanceId) {}

/// No window keeps a strip off Windows.
#[cfg(not(windows))]
pub(crate) const fn hold<R: Runtime>(_: &WebviewWindow<R>, _: &InstanceId) {}

/// No window keeps a strip off Windows.
#[cfg(not(windows))]
pub(crate) const fn let_go<R: Runtime>(_: &AppHandle<R>, _: &InstanceId) {}

/// No window keeps a strip off Windows, so none needs fitting to the work area.
#[cfg(not(windows))]
pub(crate) const fn look<R: Runtime>(_: &AppHandle<R>) {}

/// No window keeps a strip off Windows, so none needs fitting to the work area.
#[cfg(not(windows))]
pub(crate) const fn look_later<R: Runtime>(_: &AppHandle<R>) {}

/// Notes that the window of `instance` is to keep `strip`, or on `None` none.
pub(crate) fn want<R: Runtime>(app: &AppHandle<R>, instance: &InstanceId, strip: Option<Strip>) {
    let edges = app.state::<Edges>();
    let mut wanted = lock(&edges.wanted);
    match strip {
        Some(strip) => wanted.insert(instance.clone(), strip),
        None => wanted.remove(instance),
    };
}

/// Gives back the strip the window of `instance` keeps, as it has gone.
pub(crate) fn release<R: Runtime>(app: &AppHandle<R>, instance: &InstanceId) {
    want(app, instance, None);
    #[cfg(windows)]
    shell::give_back(app, instance);
}

/// Gives back every strip, as the desk ends.
pub(crate) fn release_all<R: Runtime>(app: &AppHandle<R>) {
    let edges = app.state::<Edges>();
    lock(&edges.wanted).clear();
    #[cfg(windows)]
    let _held = core::mem::take(&mut *lock(&edges.bars));
}

#[cfg(windows)]
mod shell {
    use std::time::{Duration, Instant};

    use qordia_core::{InstanceId, lock};
    use qordia_sys_windows::{AppBar, Rect};
    use qordia_types::reserved_edge_v1::Edge;
    use qordia_windows::{Area, Monitor, Strip, along, fitted};
    use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, Runtime, WebviewWindow};

    use super::{Edges, release};

    /// How long the system takes to move windows once the shell grants or takes back a strip. A
    /// window that leaves its strip within this time is put back there, and later moves are
    /// someone else's. After it, the desk fits the maximised windows the system has not.
    const SETTLING: Duration = Duration::from_secs(2);

    /// How many times a window is put back in its strip after each claim, so it cannot fight
    /// another program.
    const CORRECTIONS: u8 = 3;

    /// The app bar of a window, where and when the shell granted its strip, and how many times
    /// the window has been put back there since.
    pub(super) struct Held {
        bar: AppBar,
        granted: Area,
        claimed: Instant,
        corrections: u8,
    }

    /// Has `window`, of `instance`, keep the strip it is to keep and go there, or give its strip
    /// back. It logs what fails and keeps none, and unless a newer strip has been asked for since,
    /// lays the window along the edge over other windows, as the module that asked does not place
    /// it. The window shows or hides all the same.
    pub(crate) fn apply<R: Runtime>(window: &WebviewWindow<R>, instance: &InstanceId) {
        let app = window.app_handle();
        let edges = app.state::<Edges>();
        let wanted = lock(&edges.wanted).get(instance).copied();
        let Some(strip) = wanted else {
            return release(app, instance);
        };
        changed(&edges);
        if let Err(error) = keep(window, instance, strip) {
            tracing::warn!(%instance, %error, "cannot keep an edge of the screen");
            let mut wanted = lock(&edges.wanted);
            let latest = wanted.get(instance) == Some(&strip);
            if latest {
                wanted.remove(instance);
            }
            drop(wanted);
            give_back(app, instance);
            if latest && let Err(error) = lie_along(window, instance, strip) {
                tracing::warn!(%instance, %error, "cannot put a window along an edge of the screen");
            }
        }
    }

    /// Puts `window`, of `instance`, all along the edge of `strip` in the primary monitor's work area.
    fn lie_along<R: Runtime>(
        window: &WebviewWindow<R>,
        instance: &InstanceId,
        strip: Strip,
    ) -> tauri::Result<()> {
        let Some(primary) = primary(window)? else {
            return Ok(());
        };
        put(
            window,
            instance,
            along(primary.work, strip.edge(), strip.depth(&primary)),
        )
    }

    fn primary<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<Option<Monitor>> {
        Ok(window
            .primary_monitor()?
            .as_ref()
            .map(crate::screen::monitor))
    }

    /// Registers `window` as an app bar, or again if the shell has forgotten it, has it keep
    /// `strip` on the primary monitor, and puts the window where the shell grants. A bar the
    /// shell does not answer about is given back.
    fn keep<R: Runtime>(
        window: &WebviewWindow<R>,
        instance: &InstanceId,
        strip: Strip,
    ) -> tauri::Result<()> {
        let refused = |what: &str| -> tauri::Error {
            std::io::Error::other(format!("the shell {what}")).into()
        };
        let primary = primary(window)?.ok_or_else(|| refused("lists no monitor"))?;
        let edges = window.state::<Edges>();
        let held = lock(&edges.bars).remove(instance);
        let bar = if let Some(Held { bar, .. }) = held {
            if bar.renew() {
                tracing::info!(%instance, "the shell had forgotten an edge, so it keeps it again");
            }
            bar
        } else {
            let window = window.hwnd()?.0.addr();
            AppBar::new(window).ok_or_else(|| refused("refused an app bar"))?
        };
        let granted = place(&bar, strip, &primary).ok_or_else(|| refused("did not answer"))?;
        let held = Held {
            bar,
            granted,
            claimed: Instant::now(),
            corrections: 0,
        };
        lock(&edges.bars).insert(instance.clone(), held);
        put(window, instance, granted)
    }

    /// Puts `window`, of `instance`, back in its strip if it keeps one and has just left it: once
    /// the shell grants a new strip, the system may move a window lying in it into the work area.
    /// A window that moves later, or is minimised, stays where it is.
    pub(crate) fn hold<R: Runtime>(window: &WebviewWindow<R>, instance: &InstanceId) {
        let edges = window.state::<Edges>();
        let mut bars = lock(&edges.bars);
        let Some(held) = bars.get_mut(instance) else {
            return;
        };
        let settled = held.claimed.elapsed() > SETTLING;
        if settled || held.corrections >= CORRECTIONS || window.is_minimized().unwrap_or(true) {
            return;
        }
        let granted = held.granted;
        if lies_at(window, granted) {
            return;
        }
        let position = window.outer_position().ok();
        held.corrections = held.corrections.saturating_add(1);
        drop(bars);
        tracing::info!(%instance, ?position, "a window left its strip, so it goes back");
        if let Err(error) = put(window, instance, granted) {
            tracing::warn!(%instance, %error, "cannot put a window back in its strip");
        }
    }

    /// Has the window of `instance` stay where its own module is about to put it, off its strip too:
    /// [`hold`] is for moves by the system. It lasts until the window is given its strip again.
    pub(crate) fn let_go<R: Runtime>(app: &AppHandle<R>, instance: &InstanceId) {
        if !lock(&app.state::<Edges>().wanted).contains_key(instance) {
            return;
        }
        let (windows, module) = (app.clone(), instance.clone());
        // On the main thread, after a strip asked for before and ahead of the move.
        let letting = app.run_on_main_thread(move || {
            if let Some(held) = lock(&windows.state::<Edges>().bars).get_mut(&module) {
                held.corrections = CORRECTIONS;
            }
        });
        if let Err(error) = letting {
            tracing::warn!(%instance, %error, "cannot let a window leave its strip");
        }
    }

    /// Gives back the strip the window of `instance` keeps, if it keeps one.
    pub(super) fn give_back<R: Runtime>(app: &AppHandle<R>, instance: &InstanceId) {
        let edges = app.state::<Edges>();
        // Given back as it drops, at the end, once the lock is free.
        let held = lock(&edges.bars).remove(instance);
        if held.is_some() {
            changed(&edges);
        }
    }

    fn changed(edges: &Edges) {
        *lock(&edges.changed) = Some(Instant::now());
    }

    /// Has the desk look at maximised windows once [`SETTLING`] has passed, as a maximised window
    /// shows: one hidden as a strip was kept or given back may still fill the old work area.
    pub(crate) fn look_later<R: Runtime>(app: &AppHandle<R>) {
        changed(&app.state::<Edges>());
    }

    /// Once [`SETTLING`] has passed since a strip was last kept or given back, fits the maximised
    /// windows the system has not fitted to the new work area. Not every display has the system
    /// fit them (ADR 0010).
    pub(crate) fn look<R: Runtime>(app: &AppHandle<R>) {
        let due = lock(&app.state::<Edges>().changed).take_if(|at| at.elapsed() >= SETTLING);
        if due.is_none() {
            return;
        }
        let windows = app.clone();
        // On the main thread, which owns the windows.
        if let Err(error) = app.run_on_main_thread(move || fit_all(&windows)) {
            tracing::warn!(%error, "cannot fit maximised windows to the work area");
        }
    }

    fn fit_all<R: Runtime>(app: &AppHandle<R>) {
        for window in app.webview_windows().into_values() {
            if let Err(error) = fit(&window) {
                let label = window.label();
                tracing::warn!(label, %error, "cannot fit a maximised window to the work area");
            }
        }
    }

    /// Fits `window` as [`misfit`] says, if it shows the pages of apps or a module's.
    fn fit<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<()> {
        let label = window.label();
        if crate::page_of(label).is_none() && !crate::strip_page::is_strip(label) {
            return Ok(());
        }
        let Some(area) = misfit(window)? else {
            return Ok(());
        };
        tracing::info!(
            label,
            ?area,
            "a maximised window did not fit the work area, so it is fitted"
        );
        set_quietly(window, area)
    }

    /// Where `window` goes to fit the work area of its monitor, if it is shown maximised there and
    /// does not fit.
    fn misfit<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<Option<Area>> {
        let shown = window.is_visible()? && !window.is_minimized()? && !window.is_fullscreen()?;
        if !(shown && window.is_maximized()?) {
            return Ok(None);
        }
        let Some(monitor) = window.current_monitor()? else {
            return Ok(None);
        };
        let outer = crate::screen::area(window.outer_position()?, window.outer_size()?);
        let work = monitor.work_area();
        let work = crate::screen::area(work.position, work.size);
        Ok(fitted(outer, window.inner_size()?.width, work))
    }

    /// Moves `window` to `area` in one step, as the system moves a maximised window: it stays
    /// maximised, is not raised and does not get the keyboard.
    pub(crate) fn set_quietly<R: Runtime>(
        window: &WebviewWindow<R>,
        area: Area,
    ) -> tauri::Result<()> {
        let length = |length: u32| i32::try_from(length).unwrap_or(i32::MAX);
        let at = winsafe::POINT::with(area.x, area.y);
        let size = winsafe::SIZE::with(length(area.width), length(area.height));
        let quietly = winsafe::co::SWP::NOZORDER | winsafe::co::SWP::NOACTIVATE;
        let Some(hwnd) = crate::showing::handle(window)? else {
            return Ok(());
        };
        let set = hwnd.SetWindowPos(winsafe::HwndPlace::None, at, size, quietly);
        set.map_err(crate::showing::refused)
    }

    fn lies_at<R: Runtime>(window: &WebviewWindow<R>, area: Area) -> bool {
        let position = window.outer_position().ok();
        let size = window.inner_size().ok();
        position == Some(PhysicalPosition::new(area.x, area.y))
            && size == Some(PhysicalSize::new(area.width, area.height))
    }

    /// Puts `window` at `area`, if it is not there already, as its module may have put it there.
    fn put<R: Runtime>(
        window: &WebviewWindow<R>,
        instance: &InstanceId,
        area: Area,
    ) -> tauri::Result<()> {
        if lies_at(window, area) {
            return Ok(());
        }
        crate::steady::give_up(window.app_handle(), instance);
        window.set_position(PhysicalPosition::new(area.x, area.y))?;
        window.set_size(PhysicalSize::new(area.width, area.height))
    }

    /// Asks the shell for `strip` all along its edge of `primary`, keeps its depth from where
    /// the shell puts it, and answers where the shell grants.
    fn place(bar: &AppBar, strip: Strip, primary: &Monitor) -> Option<Area> {
        let (edge, depth) = (sys_edge(strip.edge()), strip.depth(primary));
        let moved = bar.query(edge, rect(along(primary.area, strip.edge(), depth)))?;
        let kept = rect(along(area(moved), strip.edge(), depth));
        bar.set(edge, kept).map(area)
    }

    const fn sys_edge(edge: Edge) -> qordia_sys_windows::Edge {
        use qordia_sys_windows::Edge as Sys;
        match edge {
            Edge::Left => Sys::Left,
            Edge::Top => Sys::Top,
            Edge::Right => Sys::Right,
            Edge::Bottom => Sys::Bottom,
        }
    }

    pub(crate) fn rect(area: Area) -> Rect {
        let end = |start: i32, length: u32| start.saturating_add_unsigned(length);
        Rect {
            left: area.x,
            top: area.y,
            right: end(area.x, area.width),
            bottom: end(area.y, area.height),
        }
    }

    pub(crate) fn area(rect: Rect) -> Area {
        let length = |start: i32, end: i32| end.saturating_sub(start).max(0).unsigned_abs();
        Area {
            x: rect.left,
            y: rect.top,
            width: length(rect.left, rect.right),
            height: length(rect.top, rect.bottom),
        }
    }
}
