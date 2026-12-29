//! What the user does as they drag a window or one of its edges.

use core::ptr;

use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    ISMEX_NOSEND, InSendMessageEx, IsWindowArranged, SPI_GETDRAGFULLWINDOWS, SystemParametersInfoW,
    WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE, WM_MOVING, WM_SIZING, WMSZ_BOTTOM, WMSZ_BOTTOMLEFT,
    WMSZ_BOTTOMRIGHT, WMSZ_LEFT, WMSZ_RIGHT, WMSZ_TOP, WMSZ_TOPLEFT, WMSZ_TOPRIGHT,
};
use windows_sys::core::BOOL;

use crate::app_bar::{Edge, Rect, rect};
use crate::error::SysError;
use crate::subclass::{Listener, listen};

/// What the user does with a window, with the mouse, by touch, or by keyboard from its system menu.
#[derive(Debug, PartialEq, Eq)]
pub enum Drag<'a> {
    /// They took hold of it, or of an edge.
    Began,
    /// They drag it. The rectangle is where the system is about to put it, its invisible border too,
    /// and it goes where that says then. The next one follows the pointer all the same.
    Moving(&'a mut Rect),
    /// They drag an edge, or a corner, which is two.
    Sizing {
        /// The left or the right edge, if it moves.
        across: Option<Edge>,
        /// The top or the bottom edge, if it moves.
        down: Option<Edge>,
        /// As in [`Drag::Moving`].
        to: &'a mut Rect,
    },
    /// They let go of it. If the system snapped or maximised it for that, it has.
    Ended,
}

/// Tells `heard`, on this thread, what the user does as they drag the window whose handle is `window`
/// or one of its edges. In place of whoever heard of it before, until the window is gone.
///
/// # Errors
///
/// [`SysError`] when there is no such window, or this thread did not make it.
pub fn on_drag(window: usize, heard: impl Fn(Drag<'_>) + 'static) -> Result<(), SysError> {
    listen(window, Listener::Drag, move |(message, wide, long)| {
        match message {
            WM_ENTERSIZEMOVE => heard(Drag::Began),
            WM_MOVING => change(long, |to| heard(Drag::Moving(to))),
            WM_SIZING => {
                let (across, down) = edges(wide);
                change(long, |to| heard(Drag::Sizing { across, down, to }));
            }
            WM_EXITSIZEMOVE => heard(Drag::Ended),
            _ => {}
        }
        // The window gets it too, as the libraries that made it may need it.
        false
    })
}

/// Has `heard` change the rectangle that `long`, the parameter of a message, points to.
#[allow(unsafe_code)]
fn change(long: LPARAM, heard: impl FnOnce(&mut Rect)) {
    let at: *mut RECT = ptr::with_exposed_provenance_mut(long.cast_unsigned());
    // SAFETY: the call takes null, and says who sent the message that this thread is at.
    if at.is_null() || unsafe { InSendMessageEx(ptr::null()) } != ISMEX_NOSEND {
        return;
    }
    // SAFETY: the message comes from this thread, where only the system sends one of these, with a
    // rectangle of its own that nothing else uses until we return.
    let given = unsafe { &mut *at };
    let mut to = rect(*given);
    heard(&mut to);
    *given = RECT {
        left: to.left,
        top: to.top,
        right: to.right,
        bottom: to.bottom,
    };
}

/// The edges that `wide`, the parameter of `WM_SIZING`, names.
fn edges(wide: WPARAM) -> (Option<Edge>, Option<Edge>) {
    let edge = u32::try_from(wide).unwrap_or(0);
    let across = match edge {
        WMSZ_LEFT | WMSZ_TOPLEFT | WMSZ_BOTTOMLEFT => Some(Edge::Left),
        WMSZ_RIGHT | WMSZ_TOPRIGHT | WMSZ_BOTTOMRIGHT => Some(Edge::Right),
        _ => None,
    };
    let down = match edge {
        WMSZ_TOP | WMSZ_TOPLEFT | WMSZ_TOPRIGHT => Some(Edge::Top),
        WMSZ_BOTTOM | WMSZ_BOTTOMLEFT | WMSZ_BOTTOMRIGHT => Some(Edge::Bottom),
        _ => None,
    };
    (across, down)
}

/// Whether the system snapped the window whose handle is `window` to a part of the screen, as it does
/// at its edges and with the Windows key.
#[allow(unsafe_code)]
#[must_use]
pub fn is_arranged(window: usize) -> bool {
    let window: HWND = ptr::without_provenance_mut(window);
    // SAFETY: the call takes any handle and answers 0 for one that names no window.
    unsafe { IsWindowArranged(window) != 0 }
}

/// Whether the system shows an outline of a window as the user drags it, and moves the window only once
/// they let go, as someone may have set.
#[allow(unsafe_code)]
#[must_use]
pub fn drags_outline() -> bool {
    let mut whole: BOOL = 1;
    // SAFETY: the call writes one `BOOL` for this parameter, to `whole`. If it fails it writes none.
    unsafe { SystemParametersInfoW(SPI_GETDRAGFULLWINDOWS, 0, (&raw mut whole).cast(), 0) };
    whole == 0
}

#[cfg(test)]
mod tests {
    use core::cell::RefCell;
    use std::rc::Rc;

    use windows_sys::Win32::UI::WindowsAndMessaging::SendMessageW;

    use super::*;
    use crate::unseen::window;

    #[allow(unsafe_code)]
    fn send(window: HWND, message: u32, wide: u32, to: Option<&mut RECT>) {
        let long = to.map_or(0, |to| (&raw mut *to).expose_provenance());
        // SAFETY: the window is ours, and the message carries a rectangle that outlives it, or none.
        unsafe { SendMessageW(window, message, wide as WPARAM, long.cast_signed()) };
    }

    const PLACE: RECT = RECT {
        left: 10,
        top: 20,
        right: 310,
        bottom: 220,
    };

    #[test]
    fn a_drag_is_heard_from_its_beginning_to_its_end_and_changed() {
        let window = window();
        let told = Rc::new(RefCell::new(Vec::new()));
        let tell = Rc::clone(&told);
        let heard = move |drag: Drag<'_>| {
            let what = format!("{drag:?}");
            tell.borrow_mut().push(what);
            if let Drag::Moving(to) | Drag::Sizing { to, .. } = drag {
                to.right += 5;
            }
        };
        on_drag(window.addr(), heard).unwrap();
        let mut to = PLACE;
        send(window, WM_ENTERSIZEMOVE, 0, None);
        send(window, WM_MOVING, 0, Some(&mut to));
        send(window, WM_SIZING, WMSZ_TOPRIGHT, Some(&mut to));
        send(window, WM_MOVING, 0, None);
        send(window, WM_EXITSIZEMOVE, 0, None);
        assert_eq!((to.left, to.right), (10, 320));
        let told = told.borrow();
        assert_eq!(told.len(), 4, "{told:?}");
        assert_eq!((&*told[0], &*told[3]), ("Began", "Ended"));
        let sizing = "Sizing { across: Some(Right), down: Some(Top), to: Rect { left: 10,";
        assert!(told[2].starts_with(sizing), "{told:?}");
    }

    #[test]
    fn each_part_of_the_border_is_one_edge_or_two() {
        let named = [
            (WMSZ_LEFT, Some(Edge::Left), None),
            (WMSZ_RIGHT, Some(Edge::Right), None),
            (WMSZ_TOP, None, Some(Edge::Top)),
            (WMSZ_BOTTOM, None, Some(Edge::Bottom)),
            (WMSZ_TOPLEFT, Some(Edge::Left), Some(Edge::Top)),
            (WMSZ_TOPRIGHT, Some(Edge::Right), Some(Edge::Top)),
            (WMSZ_BOTTOMLEFT, Some(Edge::Left), Some(Edge::Bottom)),
            (WMSZ_BOTTOMRIGHT, Some(Edge::Right), Some(Edge::Bottom)),
            (0, None, None),
        ];
        for (wide, across, down) in named {
            assert_eq!(edges(wide as WPARAM), (across, down), "{wide}");
        }
    }

    #[test]
    fn the_system_snapped_no_window_that_it_did_not_or_that_is_gone() {
        assert!(!is_arranged(0));
        assert!(!is_arranged(window().addr()));
    }
}
