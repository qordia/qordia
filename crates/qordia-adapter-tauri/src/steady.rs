//! Moves and resizes a module's window without what stays of it seeming to jump, on Windows (ADR 0010).
//!
//! The system moves a window at once, while WebView2, a process of its own, draws the page at the new
//! size only some frames later. Until then the window shows its old picture from its new top left
//! corner. So a still picture of what stays stands in for the window until the page says it has drawn.

use core::cell::RefCell;
use core::time::Duration;
use std::collections::BTreeMap;
use std::thread;

use qordia_core::InstanceId;
use qordia_sys_windows::{Rect, Still, cut};
use qordia_types::placed_window_v1::PlacedWindow;
use qordia_types::theme_v1::Backdrop;
use qordia_windows::{Area, Placement, Spot, stays};
use tauri::{AppHandle, LogicalSize, Manager, PhysicalSize, Runtime, WebviewWindow};

use crate::edges::{rect, set_quietly};
use crate::environment::answered;
use crate::frame::backdrop;
use crate::host::{area, dpi, put};
use crate::showing::system_handle;
use crate::{instance_of, window_of};

/// How long a window does not show whose page does not say that it has drawn.
const LONGEST: Duration = Duration::from_millis(250);
/// How long a picture stays over a window that shows again: its page has drawn, but the screen may show
/// that some frames later.
const LINGER: Duration = Duration::from_millis(100);

/// The picture that stands in for a window.
struct Held {
    /// Its number among those kept.
    number: u64,
    still: Still,
}

#[derive(Default)]
struct Pictures {
    held: BTreeMap<InstanceId, Held>,
    /// How many were kept so far.
    kept: u64,
    /// The windows that are cut to parts.
    cut: BTreeMap<InstanceId, Cut>,
}

/// What a window is cut to parts for.
#[derive(Clone, Copy)]
struct Cut {
    /// The size it has with them, in physical pixels.
    size: PhysicalSize<u32>,
    /// Whether they are all of it.
    whole: bool,
}

thread_local! {
    /// Those of the main thread, which owns the windows, so that no other ends one. Held only to read or
    /// write it.
    static PICTURES: RefCell<Pictures> = RefCell::default();
}

/// Puts `window`, of `instance`, where `placed` says. If it waits, its page is to say once it has drawn
/// at its new size ([`settle`]). Until then, or [`LONGEST`] later, a picture stands in for the window, if
/// any of it stays in place.
pub(crate) fn place<R: Runtime>(
    window: &WebviewWindow<R>,
    instance: &InstanceId,
    placed: Placement,
) -> tauri::Result<PlacedWindow> {
    let (moved, module) = (window.clone(), instance.clone());
    let changed = answered(|answer| {
        window.run_on_main_thread(move || {
            answer.send(change(&moved, &module, &placed)).ok();
        })
    });
    changed.map_err(std::io::Error::other)?
}

/// Has the window of `instance` show again, as its page has drawn, and ends its picture soon after.
pub(crate) fn settle<R: Runtime>(app: &AppHandle<R>, instance: &InstanceId) {
    let (windows, instance) = (app.clone(), instance.clone());
    on_main(app, move || {
        // Out of the map first, as the system tells the window of it.
        if let Some(Held { mut still, .. }) = end(&instance, None) {
            still.uncover();
            keep(&windows, instance, still, LINGER);
        }
    });
}

/// Ends the picture that stands in for the window of `instance` at once, if there is one, as the window
/// moves by itself or hides.
pub(crate) fn give_up<R: Runtime>(app: &AppHandle<R>, instance: &InstanceId) {
    let instance = instance.clone();
    on_main(app, move || drop(end(&instance, None)));
}

/// Has all of the window of `instance` show, if only parts of it do: its module resizes it without any, or
/// has another page.
pub(crate) fn uncut<R: Runtime>(app: &AppHandle<R>, instance: &InstanceId) {
    let (windows, instance) = (app.clone(), instance.clone());
    on_main(app, move || {
        drop(end(&instance, None));
        if cut_of(&instance).is_some_and(|cut| !cut.whole)
            && let Some(window) = window_of(&windows, &instance)
        {
            whole(&window);
        }
    });
}

/// Has all of `window`, of `instance`, show if it has another size than the one it was cut to parts at.
/// One that is minimised gets its size back. On the main thread only.
pub(crate) fn resized<R: Runtime>(window: &WebviewWindow<R>, instance: &InstanceId) {
    let other = |cut: Cut| window.inner_size().is_ok_and(|now| now != cut.size);
    if cut_of(instance).is_some_and(other) && !window.is_minimized().unwrap_or(true) {
        whole(window);
    }
}

/// Has all of `window` show, as the system draws it. On the main thread only.
pub(crate) fn whole<R: Runtime>(window: &WebviewWindow<R>) {
    if instance_of(window.label()).is_some_and(|instance| gone(&instance)) {
        show_parts(window, None);
    }
}

/// Forgets the window of `instance`, and answers whether it was cut to parts. On the main thread only.
pub(crate) fn gone(instance: &InstanceId) -> bool {
    drop(end(instance, None));
    PICTURES.with_borrow_mut(|pictures| pictures.cut.remove(instance).is_some())
}

/// What the window of `instance` is cut to parts for, if it is.
fn cut_of(instance: &InstanceId) -> Option<Cut> {
    PICTURES.with_borrow(|pictures| pictures.cut.get(instance).copied())
}

/// Notes that the window of `instance` is cut as `placed` says, for the size of `area`.
fn cut_for(instance: &InstanceId, placed: &Placement, area: Area) {
    let cut = Cut {
        size: PhysicalSize::new(area.width, area.height),
        whole: placed.parts.is_empty(),
    };
    PICTURES.with_borrow_mut(|pictures| pictures.cut.insert(instance.clone(), cut));
}

/// What of a window shows where it is `placed` on a screen at `dpi`, from its corner.
fn shown(placed: &Placement, dpi: u32) -> Vec<Rect> {
    placed.shown(dpi).into_iter().map(rect).collect()
}

/// Has only `parts` of `window` show, or all of it.
fn show_parts<R: Runtime>(window: &WebviewWindow<R>, parts: Option<&[Rect]>) {
    let shown = window
        .hwnd()
        .map_err(|error| error.to_string())
        .and_then(|hwnd| cut(hwnd.0.addr(), parts).map_err(|error| error.to_string()));
    if let Err(error) = shown {
        tracing::warn!(label = window.label(), %error, "cannot cut a window to its parts");
    }
}

/// Has the main thread run `ends`, which ends a picture.
fn on_main<R: Runtime>(app: &AppHandle<R>, ends: impl FnOnce() + Send + 'static) {
    if let Err(error) = app.run_on_main_thread(ends) {
        tracing::warn!(%error, "cannot end the picture of a window");
    }
}

/// Keeps the picture `still` for the window of `instance`, and ends it `after` a while.
fn keep<R: Runtime>(app: &AppHandle<R>, instance: InstanceId, still: Still, after: Duration) {
    let number = PICTURES.with_borrow_mut(|pictures| {
        pictures.kept = pictures.kept.wrapping_add(1);
        pictures.kept
    });
    end_later(app, &instance, number, after);
    let held = Held { number, still };
    PICTURES.with_borrow_mut(|pictures| pictures.held.insert(instance, held));
}

/// Takes the picture that stands in for the window of `instance`, if there is one, and if its number is
/// `number` where that is given. It ends as it drops.
fn end(instance: &InstanceId, number: Option<u64>) -> Option<Held> {
    PICTURES.with_borrow_mut(|pictures| {
        let held = pictures.held.get(instance)?;
        let due = number.is_none_or(|number| held.number == number);
        due.then(|| pictures.held.remove(instance)).flatten()
    })
}

/// What [`place`] does on the main thread.
fn change<R: Runtime>(
    window: &WebviewWindow<R>,
    instance: &InstanceId,
    placed: &Placement,
) -> tauri::Result<PlacedWindow> {
    drop(end(instance, None));
    if !cuts(window)? {
        whole(window);
        put(window, Spot::Position(placed.at))?;
        let (width, height) = (placed.size.width(), placed.size.height());
        window.set_size(LogicalSize::new(width, height))?;
        return Ok(PlacedWindow {
            cut: false,
            waits: false,
        });
    }
    let cut = !placed.parts.is_empty();
    let scale = window.scale_factor()?;
    let after = placed.area(dpi(scale));
    // A page draws again only if its size changes, and only where somebody sees it.
    let now = PhysicalSize::new(after.width, after.height);
    let resized = page_size(window.inner_size()?, scale) != page_size(now, scale);
    let waits = resized && window.is_visible()?;
    let taken = if waits {
        picture(window, instance, placed, after)
    } else {
        Ok(None)
    };
    let still = taken.unwrap_or_else(|error| {
        tracing::warn!(%instance, %error, "a window may flicker as it changes size");
        None
    });
    cut_for(instance, placed, after);
    if still.is_none() {
        // First, so that no more of it shows as it grows.
        show_parts(window, Some(&shown(placed, dpi(scale))));
    }
    // In one step: if it moved first, it could lie on another monitor for a moment, and take its scale.
    set_quietly(window, after)?;
    let rescaled = dpi(window.scale_factor()?);
    if rescaled != dpi(scale) {
        drop(still);
        let after = placed.area(rescaled);
        cut_for(instance, placed, after);
        show_parts(window, Some(&shown(placed, rescaled)));
        window.set_size(PhysicalSize::new(after.width, after.height))?;
        return Ok(PlacedWindow { cut, waits: false });
    }
    if let Some(still) = still {
        keep(window.app_handle(), instance.clone(), still, LONGEST);
    }
    Ok(PlacedWindow { cut, waits })
}

/// How large a page is, to itself, in a window of `size` on a screen at `scale`: in whole logical pixels,
/// as WebView2 has it reach the edges.
fn page_size(size: PhysicalSize<u32>, scale: f64) -> LogicalSize<f64> {
    let LogicalSize { width, height } = size.to_logical::<f64>(scale);
    LogicalSize::new(width.ceil(), height.ceil())
}

/// Whether the desk can cut `window` to parts of it, and hold a picture of it. The system draws the
/// frame of one that has any, and over all of a window with a backdrop, whatever parts of it show.
fn cuts<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<bool> {
    let plain = !window.is_decorated()? && !window.is_maximized()?;
    Ok(plain && backdrop(window) == Backdrop::None)
}

/// A picture of what stays of `window`, of `instance`, as it goes to `after`, in its place, for the window
/// to show as `placed` says once it ends. None if nothing stays, or only parts of that show, as a picture
/// has no gaps, or the window is minimised or kept out of pictures.
fn picture<R: Runtime>(
    window: &WebviewWindow<R>,
    instance: &InstanceId,
    placed: &Placement,
    after: Area,
) -> tauri::Result<Option<Still>> {
    let before = area(window.outer_position()?, window.outer_size()?);
    let Some(kept) = stays(before, after) else {
        return Ok(None);
    };
    let gaps = if kept == before {
        cut_of(instance).is_some_and(|cut| !cut.whole)
    } else {
        !placed.parts.is_empty()
    };
    if gaps {
        return Ok(None);
    }
    let Some(hwnd) = system_handle(window.hwnd()?.0)? else {
        return Ok(None);
    };
    let free = hwnd.GetWindowDisplayAffinity() == Ok(winsafe::co::WDA::NONE);
    if !free || hwnd.IsIconic() {
        return Ok(None);
    }
    let still = Still::over(
        hwnd.ptr().addr(),
        rect(kept),
        shown(placed, dpi(window.scale_factor()?)),
    );
    still
        .map(Some)
        .map_err(|error| std::io::Error::other(error).into())
}

/// Ends the picture `number` of `instance` `after` a while, unless it has ended.
fn end_later<R: Runtime>(app: &AppHandle<R>, instance: &InstanceId, number: u64, after: Duration) {
    let (app, instance) = (app.clone(), instance.clone());
    tauri::async_runtime::spawn_blocking(move || {
        thread::sleep(after);
        on_main(&app, move || {
            if end(&instance, Some(number)).is_some() && after == LONGEST {
                tracing::debug!(%instance, "a page did not say in time that it had drawn");
            }
        });
    });
}
