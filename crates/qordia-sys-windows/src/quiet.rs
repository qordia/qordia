//! Showing windows while the keyboard stays where it is.

use core::ptr;

use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, HCBT_ACTIVATE, HHOOK, SetWindowsHookExW, UnhookWindowsHookEx, WH_CBT,
};

use crate::error::SysError;

/// The hook that refuses, until this is dropped.
struct Refusing(HHOOK);

impl Drop for Refusing {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        // SAFETY: the hook is ours, and is removed once.
        unsafe { UnhookWindowsHookEx(self.0) };
    }
}

/// Runs `this`, in which no window of this thread gets the keyboard, whatever shows it and however.
///
/// # Errors
///
/// [`SysError`] when the system refuses, and `this` has not run.
#[allow(unsafe_code)]
pub fn quietly<T>(this: impl FnOnce() -> T) -> Result<T, SysError> {
    // SAFETY: `refuse` is a hook procedure that lives as long as the program, and hears of this thread
    // alone, so no module is named.
    let hook =
        unsafe { SetWindowsHookExW(WH_CBT, Some(refuse), ptr::null_mut(), GetCurrentThreadId()) };
    if hook.is_null() {
        return Err(SysError::last("SetWindowsHookEx"));
    }
    let _refusing = Refusing(hook);
    Ok(this())
}

/// The hook procedure, which the system calls on this thread before it gives a window the keyboard, and
/// for some else.
#[allow(unsafe_code)]
unsafe extern "system" fn refuse(code: i32, wide: WPARAM, long: LPARAM) -> LRESULT {
    if code.cast_unsigned() == HCBT_ACTIVATE {
        return 1;
    }
    // SAFETY: these are the arguments the system called with. It ignores the null hook.
    unsafe { CallNextHookEx(ptr::null_mut(), code, wide, long) }
}

#[cfg(test)]
mod tests {
    use winsafe::{HWND, co};

    use super::*;
    use crate::lend::tests::window;

    #[test]
    fn a_window_shows_without_the_keyboard() {
        let (first, second) = (window(200, 100), window(200, 100));
        second.ShowWindow(co::SW::HIDE);
        // It has none to give back, which winsafe takes for a failure.
        first.SetActiveWindow().ok();
        quietly(|| second.ShowWindow(co::SW::SHOW)).unwrap();
        assert!(second.IsWindowVisible());
        assert_eq!(HWND::GetActiveWindow().as_ref(), Some(&first));
        second.ShowWindow(co::SW::HIDE);
        second.ShowWindow(co::SW::SHOW);
        assert_eq!(HWND::GetActiveWindow(), Some(second), "as it would have");
    }
}
