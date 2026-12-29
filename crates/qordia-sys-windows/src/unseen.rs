//! A window that nobody sees, with a system menu, for tests.

use core::ptr;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, HWND_MESSAGE, WS_SYSMENU};

use crate::wide::wide;

#[allow(unsafe_code)]
pub(crate) fn window() -> HWND {
    let class = wide("STATIC").unwrap();
    let none = ptr::null_mut();
    // SAFETY: the class is the system's and its name ends with a NUL. The rest may be null.
    let window = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            ptr::null(),
            WS_SYSMENU,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            none,
            none,
            ptr::null(),
        )
    };
    assert!(!window.is_null());
    window
}
