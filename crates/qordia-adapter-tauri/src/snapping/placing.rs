//! Where the user sees windows, and putting several there in one step.

use qordia_sys_windows::Rect;
use qordia_windows::Area;
use winsafe::{DwmAttr, HDWP, HWND, HwndPlace, POINT, RECT, SIZE, SysResult, co};

use crate::edges::{area, rect};

/// The border around what the user sees of a window, which takes the pointer and shows nothing.
#[derive(Clone, Copy)]
pub(super) struct Border {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl Border {
    /// That of `window`, or `None` once it is gone.
    pub(super) fn of(window: &HWND) -> Option<Self> {
        let (outer, seen) = (window.GetWindowRect().ok()?, rect(visible_area(window)?));
        Some(Self {
            left: seen.left.saturating_sub(outer.left),
            top: seen.top.saturating_sub(outer.top),
            right: outer.right.saturating_sub(seen.right),
            bottom: outer.bottom.saturating_sub(seen.bottom),
        })
    }

    /// What the user sees of a window at `outer`.
    pub(super) fn within(self, outer: Rect) -> Area {
        area(Rect {
            left: outer.left.saturating_add(self.left),
            top: outer.top.saturating_add(self.top),
            right: outer.right.saturating_sub(self.right),
            bottom: outer.bottom.saturating_sub(self.bottom),
        })
    }

    /// Where a window is of which the user sees `seen`.
    pub(super) fn around(self, seen: Area) -> Rect {
        let seen = rect(seen);
        Rect {
            left: seen.left.saturating_sub(self.left),
            top: seen.top.saturating_sub(self.top),
            right: seen.right.saturating_add(self.right),
            bottom: seen.bottom.saturating_add(self.bottom),
        }
    }
}

/// What the user sees of `window`, without its [`Border`].
pub(crate) fn visible_area(window: &HWND) -> Option<Area> {
    match window.DwmGetWindowAttribute(co::DWMWA::EXTENDED_FRAME_BOUNDS) {
        Ok(DwmAttr::ExtendedFrameBounds(RECT {
            left,
            top,
            right,
            bottom,
        })) => Some(area(Rect {
            left,
            top,
            right,
            bottom,
        })),
        _ => None,
    }
}

/// Puts each of `windows` where the user is to see it, all in one step, and leaves the keyboard and what
/// is in front as they are. One that comes to a monitor of another scale gets another size from the
/// system for it, so it is put there again.
pub(super) fn put<'a>(windows: impl Iterator<Item = (&'a HWND, Area)>) {
    let mut windows: Vec<(&HWND, Area)> = windows.collect();
    for _ in 0..2 {
        windows.retain(|(window, area)| visible_area(window).is_some_and(|now| now != *area));
        if windows.is_empty() {
            return;
        }
        if let Err(error) = put_once(&windows) {
            tracing::warn!(%error, "cannot move the windows of a group");
        }
    }
}

fn put_once(windows: &[(&HWND, Area)]) -> SysResult<()> {
    let count = u32::try_from(windows.len()).unwrap_or(u32::MAX);
    // They move as it drops.
    let mut all = HDWP::BeginDeferWindowPos(count)?;
    let quietly = co::SWP::NOZORDER | co::SWP::NOOWNERZORDER | co::SWP::NOACTIVATE;
    for (window, area) in windows {
        let Some(border) = Border::of(window) else {
            continue;
        };
        let to = border.around(*area);
        let at = POINT::with(to.left, to.top);
        let size = SIZE::with(
            to.right.saturating_sub(to.left),
            to.bottom.saturating_sub(to.top),
        );
        all.DeferWindowPos(window, HwndPlace::None, at, size, quietly)?;
    }
    Ok(())
}
