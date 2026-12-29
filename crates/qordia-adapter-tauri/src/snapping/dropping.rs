//! The windows whose title bar, or strip of tabs, the user can drop another one on, which is a tab there
//! from then on.

use qordia_core::{InstanceId, Srgb8};
use qordia_windows::{Area, FrameColors};
use tauri::{AppHandle, Runtime, WebviewWindow};
use winsafe::{EnumWindows, GetCursorPos, GetSysColor, HWND, POINT, co};

use super::dragging::is_in_sight;
use super::placing::visible_area;
use super::{Shown, arrangement};
use crate::showing::hwnd_of;
use crate::strip_page::pixels_in;
use crate::{frame, tabs};

/// A window that the one the user drags can share a frame with.
pub(super) struct Target<R: Runtime> {
    pub(super) instance: InstanceId,
    pub(super) window: WebviewWindow<R>,
    hwnd: HWND,
    /// Its title bar, and the strip of tabs under that if it has one.
    bar: Area,
}

/// Those of `others` that `held` can share a frame with.
pub(super) fn targets<R: Runtime>(
    app: &AppHandle<R>,
    held: &Shown<R>,
    others: &[Shown<R>],
) -> Vec<Target<R>> {
    if !tabs::are_on(app) || !held.may_share() {
        return Vec::new();
    }
    let arrangement = arrangement(app);
    let has_room = |other: &&Shown<R>| {
        let room = arrangement.check_room(&held.instance, &other.instance);
        room.is_ok()
    };
    let fit = others.iter().filter(has_room);
    fit.filter(|other| other.may_share())
        .filter_map(Target::of)
        .collect()
}

/// The one of `targets` whose bar the pointer is on, with nothing over it there but `held`, and the place
/// among its tabs, if it has any.
pub(super) fn under_pointer<R: Runtime>(
    app: &AppHandle<R>,
    targets: &[Target<R>],
    held: &HWND,
) -> Option<(usize, Option<usize>)> {
    let at = GetCursorPos().ok()?;
    let is_on = |target: &Target<R>| target.bar.holds(at.x, at.y);
    if !targets.iter().any(is_on) {
        // Without a look at every window there is.
        return None;
    }
    let front = in_front_at(at, held)?;
    let is_there = |target: &Target<R>| target.hwnd == front && is_on(target);
    let index = targets.iter().position(is_there)?;
    let across = front.ScreenToClient(at).ok()?.x;
    let label = targets.get(index)?.window.label();
    Some((index, tabs::place_at(app, label, across)))
}

/// The window that the user sees at `at`, or would if `held` were not there.
fn in_front_at(at: POINT, held: &HWND) -> Option<HWND> {
    let mut front = None;
    let look = |window: HWND| {
        let is_there = window != *held
            && is_in_sight(&window)
            // One that lets the pointer through shows what is under it.
            && !window.style_ex().has(co::WS_EX::TRANSPARENT)
            && visible_area(&window).is_some_and(|area| area.holds(at.x, at.y));
        if is_there {
            front = Some(window);
        }
        !is_there
    };
    // From the front to the back. That it stops before the last counts as a failure.
    EnumWindows(look).ok();
    front
}

impl<R: Runtime> Target<R> {
    fn of(shown: &Shown<R>) -> Option<Self> {
        let window = shown.window.clone();
        let hwnd = hwnd_of(&window)?;
        let page = hwnd.ClientToScreen(POINT::default()).ok()?;
        let strip = pixels_in(&window).ok()?;
        let bar = page.y.saturating_add(strip) - shown.state.seen.y;
        Some(Self {
            instance: shown.instance.clone(),
            window,
            hwnd,
            bar: Area {
                height: u32::try_from(bar).ok()?,
                ..shown.state.seen
            },
        })
    }

    /// Has its title bar show that what the user drags would be a tab of it.
    pub(super) fn mark(&self) {
        let color = |which| {
            let color = GetSysColor(which);
            Srgb8 {
                red: color.GetRValue(),
                green: color.GetGValue(),
                blue: color.GetBValue(),
            }
        };
        let back = color(co::COLOR::HIGHLIGHT);
        let colors = FrameColors {
            background: back,
            text: color(co::COLOR::HIGHLIGHTTEXT),
            border: back,
        };
        frame::mark(&self.window, Some(colors));
    }

    /// Has its strip, if it has one, show at which `place` that would be.
    pub(super) fn aim(&self, app: &AppHandle<R>, place: Option<usize>) {
        tabs::aim(app, self.window.label(), place);
    }

    /// Has it look as before.
    pub(super) fn unmark(&self, app: &AppHandle<R>) {
        frame::mark(&self.window, None);
        self.aim(app, None);
    }
}
