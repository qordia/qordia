//! Where windows and monitors are, from the domain's terms to Tauri's and back.

use qordia_windows::{Area, Corner, Monitor, Position, Spot};
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize, Runtime, WebviewWindow,
};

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

/// The length `logical` on a screen that scales by `scale`, in physical pixels.
#[cfg(windows)]
pub(crate) fn physical(logical: u32, scale: f64) -> i32 {
    LogicalSize::new(logical, logical)
        .to_physical::<i32>(scale)
        .height
}

/// The pixels per inch of something scaled by `factor`.
pub(crate) fn dpi(factor: f64) -> u32 {
    LogicalSize::new(96, 96).to_physical(factor).width
}
