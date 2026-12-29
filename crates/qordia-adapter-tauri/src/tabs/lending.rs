//! The pages that frames have borrowed. All of it is for the main thread, which owns the windows.

use core::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use qordia_core::InstanceId;
use qordia_sys_windows::{Lent, Rect, lend};
use tauri::{LogicalSize, Runtime, WebviewWindow};
use winsafe::{HWND, WINDOWPLACEMENT, co};

use crate::edges::set_quietly;
use crate::screen::area;
use crate::showing::{handle, refused};
use crate::strip_page::height_in;

thread_local! {
    /// Each by the window that it belongs to. Held only to read or write it, as what is done with a page
    /// has the system tell of it before that is done.
    static PAGES: RefCell<BTreeMap<InstanceId, Rc<Lent>>> = const { RefCell::new(BTreeMap::new()) };
}

/// The page of the window of `instance`, if a frame has it.
pub(super) fn page(instance: &InstanceId) -> Option<Rc<Lent>> {
    PAGES.with_borrow(|pages| pages.get(instance).map(Rc::clone))
}

/// Has the page of the window of `instance` go back to it, if a frame has it.
pub(super) fn give_back(instance: &InstanceId) {
    // Out of the map before it goes.
    drop(PAGES.with_borrow_mut(|pages| pages.remove(instance)));
}

/// Has `frame` borrow the page of `own`, the window of `instance`. It does not show yet. Answers whether
/// it could.
pub(super) fn borrow<R: Runtime>(
    own: &WebviewWindow<R>,
    instance: &InstanceId,
    frame: &WebviewWindow<R>,
) -> tauri::Result<bool> {
    let (Some(owner), Some(to)) = (handle(own)?, handle(frame)?) else {
        return Ok(false);
    };
    let (owner, area) = (owner.ptr().addr(), page_area(frame, &to)?);
    let (to, its) = (to.ptr().addr(), instance.clone());
    // At once, as this is the main thread.
    own.with_webview(
        move |webview| match lend(&webview.controller(), owner, to, area) {
            Ok(page) => {
                PAGES.with_borrow_mut(|pages| pages.insert(its, Rc::new(page)));
            }
            Err(error) => tracing::warn!(instance = %its, %error, "a window keeps its page"),
        },
    )?;
    Ok(page(instance).is_some())
}

/// Puts `page` where `frame` shows it.
pub(super) fn fit<R: Runtime>(page: &Lent, frame: &WebviewWindow<R>) -> tauri::Result<()> {
    if let Some(hwnd) = handle(frame)? {
        page.fit(page_area(frame, &hwnd)?).map_err(refused)?;
    }
    Ok(())
}

/// Where `frame`, whose window is `hwnd`, shows the page in front: all below the strip, or everywhere
/// while it is full screen.
fn page_area<R: Runtime>(frame: &WebviewWindow<R>, hwnd: &HWND) -> tauri::Result<Rect> {
    let whole = hwnd.GetClientRect().map_err(refused)?;
    let top = physical(height_in(frame), frame.scale_factor()?);
    Ok(Rect {
        left: 0,
        top: top.min(whole.bottom),
        right: whole.right,
        bottom: whole.bottom,
    })
}

/// The height `logical` on a screen that scales by `scale`, in physical pixels.
pub(super) fn physical(logical: u32, scale: f64) -> i32 {
    LogicalSize::new(logical, logical)
        .to_physical::<i32>(scale)
        .height
}

/// Has `to` be where `from` is and as large, and maximised or minimised as that is once it shows. Neither is
/// full screen then.
pub(super) fn stand_in<R: Runtime>(
    from: &WebviewWindow<R>,
    to: &WebviewWindow<R>,
) -> tauri::Result<()> {
    let (Some(source), Some(hwnd)) = (handle(from)?, handle(to)?) else {
        return Ok(());
    };
    at_own_place(from)?;
    at_own_place(to)?;
    let (is_maximised, is_minimised) = (from.is_maximized()?, from.is_minimized()?);
    at_own_size(to)?;
    // Twice, as the system gives a window another size when it comes to a screen of another scale.
    for _ in 0..2 {
        if is_maximised || is_minimised {
            let mut placed = WINDOWPLACEMENT::default();
            source.GetWindowPlacement(&mut placed).map_err(refused)?;
            placed.showCmd = co::SW::HIDE;
            hwnd.SetWindowPlacement(&placed).map_err(refused)?;
        } else {
            set_quietly(to, area(from.outer_position()?, from.outer_size()?))?;
        }
    }
    if is_maximised {
        to.maximize()?;
    }
    if is_minimised {
        to.minimize()?;
    }
    Ok(())
}

/// Has `window` be full screen no longer.
fn at_own_place<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<()> {
    if window.is_fullscreen()? {
        window.set_fullscreen(false)?;
    }
    Ok(())
}

/// Has `window` be neither maximised nor minimised.
pub(super) fn at_own_size<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<()> {
    if window.is_minimized()? {
        window.unminimize()?;
    }
    if window.is_maximized()? {
        window.unmaximize()?;
    }
    Ok(())
}
