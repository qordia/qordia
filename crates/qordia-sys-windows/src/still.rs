//! Which parts of a window show, and a still picture of one that stands in for the window while that
//! draws itself again.

use core::ptr;

use windows_sys::Win32::Storage::Xps::PrintWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::PW_RENDERFULLCONTENT;
use winsafe::prelude::Handle;
use winsafe::{
    AtomStr, BLENDFUNCTION, COLORREF, HDC, HINSTANCE, HRGN, HWND, IdMenu, POINT, RECT, SIZE, co,
};

use crate::app_bar::Rect;
use crate::error::SysError;

/// Has only `parts` of the window of this thread whose handle is `window` show, in pixels from its
/// corner, or on `None` all of it. The rest takes no press either: that goes to what is behind it.
///
/// # Errors
///
/// [`SysError`] when the system refuses, as for a window that is gone.
pub fn cut(window: usize, parts: Option<&[Rect]>) -> Result<(), SysError> {
    set_region(&handle(window), parts)
}

/// A still picture of part of a window, over that part. Until [`Self::uncover`] the window itself does
/// not show, and may move, change size and draw, and the picture takes the presses meant for it. The
/// picture shows for as long as this lives. It ends on the thread that made it, as the system asks.
#[derive(Debug)]
pub struct Still {
    window: HWND,
    picture: HWND,
    /// The parts of the window that show again, until they do.
    parts: Option<Vec<Rect>>,
}

impl Still {
    /// Takes a picture of the window of this thread whose handle is `window`, shows `part` of it there,
    /// which is in pixels of the screen, and has the window itself show no more. Once it shows again,
    /// only its `parts` do, as [`cut`] takes them.
    ///
    /// # Errors
    ///
    /// [`SysError`] when the system refuses any of that. The window is then as the system left it.
    pub fn over(window: usize, part: Rect, parts: Vec<Rect>) -> Result<Self, SysError> {
        let window = handle(window);
        let whole = window.GetWindowRect().map_err(failed("GetWindowRect"))?;
        let screen = HWND::NULL.GetDC().map_err(failed("GetDC"))?;
        let memory = screen
            .CreateCompatibleDC()
            .map_err(failed("CreateCompatibleDC"))?;
        let bitmap = screen
            .CreateCompatibleBitmap(whole.right - whole.left, whole.bottom - whole.top)
            .map_err(failed("CreateCompatibleBitmap"))?;
        let _drawn = memory
            .SelectObject(&*bitmap)
            .map_err(failed("SelectObject"))?;
        print(&window, &memory)?;
        let picture = popup(&window)?;
        // From here on it ends as it drops, whatever fails.
        let still = Self {
            window,
            picture,
            parts: Some(parts),
        };
        still.show(&memory, part, whole)?;
        set_region(&still.window, Some(&[]))?;
        Ok(still)
    }

    /// Shows `part` of the screen from the picture of the window, which was at `whole`, that is in `memory`.
    fn show(&self, memory: &HDC, part: Rect, whole: RECT) -> Result<(), SysError> {
        let from = POINT::with(part.left - whole.left, part.top - whole.top);
        self.picture
            .UpdateLayeredWindow(
                None,
                Some(&POINT::with(part.left, part.top)),
                Some(&SIZE::with(part.right - part.left, part.bottom - part.top)),
                Some(memory),
                Some(&from),
                COLORREF::default(),
                &BLENDFUNCTION::default(),
                co::ULW::OPAQUE,
            )
            .map_err(failed("UpdateLayeredWindow"))?;
        // It answers whether the picture showed before.
        self.picture.ShowWindow(co::SW::SHOWNOACTIVATE);
        Ok(())
    }

    /// Has the parts of the window show again, under the picture, and take their presses.
    pub fn uncover(&mut self) {
        let Some(parts) = self.parts.take() else {
            return;
        };
        // It fails only for a window that is gone.
        set_region(&self.window, Some(&parts)).ok();
        self.picture
            .set_style_ex(self.picture.style_ex() | co::WS_EX::TRANSPARENT);
    }
}

impl Drop for Still {
    fn drop(&mut self) {
        self.uncover();
        // It fails only once the window is gone, which takes its picture with it.
        self.picture.DestroyWindow().ok();
    }
}

#[allow(unsafe_code)]
fn handle(window: usize) -> HWND {
    // SAFETY: every call here takes any handle, and fails for one that names no window.
    unsafe { HWND::from_ptr(ptr::without_provenance_mut(window)) }
}

/// Has only `parts` of `window` show, as [`cut`] does.
fn set_region(window: &HWND, parts: Option<&[Rect]>) -> Result<(), SysError> {
    let Some(parts) = parts else {
        return window
            .SetWindowRgn(&HRGN::NULL, true)
            .map_err(failed("SetWindowRgn"));
    };
    let mut region = HRGN::CreateRectRgn(RECT::default()).map_err(failed("CreateRectRgn"))?;
    for &Rect {
        left,
        top,
        right,
        bottom,
    } in parts
    {
        let bounds = RECT {
            left,
            top,
            right,
            bottom,
        };
        let part = HRGN::CreateRectRgn(bounds).map_err(failed("CreateRectRgn"))?;
        region
            .CombineRgn(&region, &part, co::RGN::OR)
            .map_err(failed("CombineRgn"))?;
    }
    window
        .SetWindowRgn(&region, true)
        .map_err(failed("SetWindowRgn"))?;
    // It is the system's now.
    let _given = region.leak();
    Ok(())
}

/// Draws `window` into `memory` as the system shows it, with what other processes draw in it.
#[allow(unsafe_code)]
fn print(window: &HWND, memory: &HDC) -> Result<(), SysError> {
    // SAFETY: the call takes any handle of a window. The memory's is live, as it is borrowed.
    match unsafe { PrintWindow(window.ptr(), memory.ptr(), PW_RENDERFULLCONTENT) } {
        0 => Err(SysError::last("PrintWindow")),
        _ => Ok(()),
    }
}

/// A window for a picture, which stays over `owner`, is gone with it, and has no button in the taskbar.
#[allow(unsafe_code)]
fn popup(owner: &HWND) -> Result<HWND, SysError> {
    let style = co::WS_EX::LAYERED | co::WS_EX::NOACTIVATE | co::WS_EX::TOOLWINDOW;
    // SAFETY: the class is the system's own, whose procedure handles every message, and it takes no
    // parameter. The call fails for an owner that is no window.
    let made = unsafe {
        HWND::CreateWindowEx(
            style,
            AtomStr::from_str("STATIC"),
            None,
            // It takes presses, where this class would hand them on.
            co::WS::POPUP | co::SS::NOTIFY.into(),
            POINT::default(),
            SIZE::default(),
            Some(owner),
            IdMenu::None,
            &HINSTANCE::NULL,
            None,
        )
    };
    made.map_err(failed("CreateWindowExW"))
}

/// What to report when `call` fails.
fn failed(call: &'static str) -> impl FnOnce(co::ERROR) -> SysError {
    move |error| SysError {
        call,
        code: error.raw(),
    }
}

#[cfg(test)]
mod tests {
    use winsafe::msg::WmNcHitTest;

    use super::*;

    /// A window of 60 by 40 pixels.
    fn window() -> HWND {
        let window = popup(&HWND::NULL).unwrap();
        // The system draws a layered window only once that has a picture of its own.
        window.set_style_ex(co::WS_EX::TOOLWINDOW);
        let (at, size) = (POINT::with(20, 30), SIZE::with(60, 40));
        let flags = co::SWP::NOACTIVATE | co::SWP::NOZORDER;
        window
            .SetWindowPos(winsafe::HwndPlace::None, at, size, flags)
            .unwrap();
        window.ShowWindow(co::SW::SHOWNOACTIVATE);
        window
    }

    /// What kind of region `window` has, if any.
    fn region(window: &HWND) -> Option<co::REGION> {
        let region = HRGN::CreateRectRgn(RECT::default()).unwrap();
        window.GetWindowRgn(&region).ok()
    }

    /// Whether `window` takes a press on it, rather than leaving it to what is behind it.
    fn takes_presses(window: &HWND) -> bool {
        let at = window.GetWindowRect().unwrap();
        let cursor_pos = POINT::with(at.left + 1, at.top + 1);
        // SAFETY: the message holds a point, and is answered with a number.
        #[allow(unsafe_code)]
        let hit = unsafe { window.SendMessage(WmNcHitTest { cursor_pos }) };
        hit == co::HT::CLIENT && !window.style_ex().has(co::WS_EX::TRANSPARENT)
    }

    const fn area([left, top, right, bottom]: [i32; 4]) -> Rect {
        Rect {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn a_picture_stands_in_for_its_window_until_the_parts_of_that_show() {
        let window = window();
        let (at, kept) = (window.ptr().addr(), area([20, 50, 80, 70]));
        let parts = [area([0, 0, 60, 10]), area([0, 20, 30, 40])];
        let mut still = Still::over(at, kept, parts.to_vec()).unwrap();
        let shown = still.picture.GetWindowRect().unwrap();
        assert_eq!(
            area([shown.left, shown.top, shown.right, shown.bottom]),
            kept
        );
        assert!(still.picture.IsWindowVisible() && takes_presses(&still.picture));
        assert_eq!(region(&window), Some(co::REGION::NULL));

        still.uncover();
        assert_eq!(region(&window), Some(co::REGION::COMPLEX));
        assert!(still.picture.IsWindowVisible() && !takes_presses(&still.picture));

        drop(still);
        assert_eq!(region(&window), Some(co::REGION::COMPLEX));
        cut(at, None).unwrap();
        assert_eq!(region(&window), None);
        window.DestroyWindow().unwrap();
        // There is no picture of a window that is gone.
        assert!(Still::over(at, kept, vec![]).is_err());
    }
}
