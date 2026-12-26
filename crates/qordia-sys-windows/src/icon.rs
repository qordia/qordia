//! The icons of a window: a small one in its title bar, and a big one, which the taskbar and Alt+Tab
//! take if there is one.

use core::ptr;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CopyIcon, DestroyIcon, HICON, ICON_BIG, ICON_SMALL, SendMessageW, WM_GETICON, WM_SETICON,
};

use crate::error::SysError;

/// A copy of a window's small icon, to be the big one of any window of this process. A window shows it
/// only for as long as this lives.
#[derive(Debug)]
pub struct BigIcon(usize);

impl BigIcon {
    /// A copy of the small icon of the window whose handle is `window`. `None` if it has none.
    ///
    /// # Errors
    ///
    /// [`SysError`] when the icon cannot be copied.
    #[allow(unsafe_code)]
    pub fn of_small(window: usize) -> Result<Option<Self>, SysError> {
        let window: HWND = ptr::without_provenance_mut(window);
        // SAFETY: the call takes any handle, and the message carries no pointer.
        let small = unsafe { SendMessageW(window, WM_GETICON, ICON_SMALL as usize, 0) };
        if small == 0 {
            return Ok(None);
        }
        let small: HICON = ptr::without_provenance_mut(small.cast_unsigned());
        // SAFETY: the call takes any handle and fails for one that names no icon.
        let copy = unsafe { CopyIcon(small) };
        if copy.is_null() {
            return Err(SysError::last("CopyIcon"));
        }
        Ok(Some(Self(copy.addr())))
    }

    /// Makes this the big icon of the window whose handle is `window`.
    #[allow(unsafe_code)]
    pub fn give(&self, window: usize) {
        let window: HWND = ptr::without_provenance_mut(window);
        // SAFETY: the call takes any handle. The message carries the handle of an icon, which is ours, and
        // the system checks it each time it draws it.
        unsafe { SendMessageW(window, WM_SETICON, ICON_BIG as usize, self.0.cast_signed()) };
    }
}

impl Drop for BigIcon {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        // SAFETY: the icon is ours, made by `CopyIcon`, and nothing uses it after this.
        unsafe { DestroyIcon(ptr::without_provenance_mut(self.0)) };
    }
}

#[cfg(test)]
mod tests {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IDI_APPLICATION, LoadIconW};

    use super::*;
    use crate::unseen::window;

    #[test]
    #[allow(unsafe_code)]
    fn a_window_keeps_a_copy_of_its_small_icon_as_its_big_one() {
        let window = window();
        assert!(BigIcon::of_small(window.addr()).unwrap().is_none());
        // SAFETY: the icon is one of the system's, which it shares with every program.
        let small = unsafe { LoadIconW(ptr::null_mut(), IDI_APPLICATION) };
        // SAFETY: the window is ours, and the icon lives as long as the system.
        unsafe {
            SendMessageW(
                window,
                WM_SETICON,
                ICON_SMALL as usize,
                small.addr().cast_signed(),
            )
        };
        let big = BigIcon::of_small(window.addr()).unwrap().unwrap();
        big.give(window.addr());
        // SAFETY: the window is ours, and the message carries no pointer.
        let has = unsafe { SendMessageW(window, WM_GETICON, ICON_BIG as usize, 0) };
        assert_eq!(has.cast_unsigned(), big.0);
        assert_ne!(big.0, small.addr());
    }
}
