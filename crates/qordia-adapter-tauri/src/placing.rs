//! Where the windows of apps and modules are, as the runtime hears of it.

use qordia_core::InstanceId;
use qordia_windows::{Area, Corner, HostEvent, Kind, Size, WindowState};
#[cfg(windows)]
use tauri::Manager;
use tauri::{PhysicalPosition, Runtime, WebviewWindow};

use crate::page_of;
use crate::screen::{area, dpi};
use crate::strip_page;

/// Where `window`, of `instance`, is, unless it has just gone. If it is minimised, or a tab whose frame is
/// not there yet, it keeps the place it had.
pub(crate) fn placed<R: Runtime>(
    window: &WebviewWindow<R>,
    instance: &InstanceId,
) -> Option<HostEvent> {
    #[cfg(windows)]
    if crate::tabs::waits(window.app_handle(), instance) {
        return None;
    }
    let instance = instance.clone();
    if window.is_minimized().unwrap_or(true) {
        return Some(HostEvent::Minimised(instance));
    }
    let state = place(window, false)?;
    Some(HostEvent::Placed {
        instance,
        corner: state.corner,
        size: state.size,
        maximised: state.maximised,
        aside: state.aside,
        seen: state.seen,
    })
}

/// Where `window` is and whether it is maximised or full screen, unless it has just gone.
pub(crate) fn place<R: Runtime>(window: &WebviewWindow<R>, focused: bool) -> Option<WindowState> {
    let scale = window.scale_factor().ok()?;
    let position = window.outer_position().ok()?;
    let size = window.inner_size().ok()?.to_logical::<u32>(scale);
    let above = strip_page::height_in(window);
    let corner = Corner {
        x: position.x,
        y: position.y,
        dpi: dpi(scale),
    };
    let kind = page_of(window.label()).map_or(Kind::App, |(kind, _)| kind);
    Some(WindowState {
        corner,
        size: Size::nearest(kind, size.width, size.height.saturating_sub(above)),
        seen: visible_area(window, position).ok()?,
        minimised: false,
        maximised: window.is_maximized().unwrap_or(false)
            || window.is_fullscreen().unwrap_or(false),
        aside: is_aside(window),
        focused,
    })
}

/// `WindowState::aside`.
#[cfg(windows)]
fn is_aside<R: Runtime>(window: &WebviewWindow<R>) -> bool {
    let hwnd = crate::showing::hwnd_of(window);
    hwnd.is_some_and(|hwnd| {
        qordia_sys_windows::is_arranged(hwnd.ptr().addr()) || crate::snapping::is_cloaked(&hwnd)
    })
}

/// Only Windows tells.
#[cfg(not(windows))]
const fn is_aside<R: Runtime>(_: &WebviewWindow<R>) -> bool {
    false
}

/// What the user sees of `window`, whose top left corner is at `position`: on Windows less than all
/// of it, as an invisible border around it takes the pointer.
fn visible_area<R: Runtime>(
    window: &WebviewWindow<R>,
    position: PhysicalPosition<i32>,
) -> tauri::Result<Area> {
    #[cfg(windows)]
    if let Some(hwnd) = crate::showing::handle(window)?
        && let Some(area) = crate::snapping::visible_area(&hwnd)
    {
        return Ok(area);
    }
    Ok(area(position, window.outer_size()?))
}
