//! Windows by their handles.

use winsafe::HWND;

/// The window whose handle is `window`, or `None` if there is none. winsafe's calls are safe, but only
/// `unsafe` code gives it a handle that another library got.
#[must_use]
pub fn window(window: usize) -> Option<HWND> {
    let window = handle(window);
    window.IsWindow().then_some(window)
}

/// The handle `window`, whether it names a window or not.
#[allow(unsafe_code)]
pub(crate) fn handle(window: usize) -> HWND {
    // SAFETY: a handle is a number that the system looks up in each call, and refuses if it names no
    // window. `HWND` neither closes it nor reads what is at that address.
    unsafe { HWND::from_ptr(core::ptr::without_provenance_mut(window)) }
}

#[cfg(test)]
mod tests {
    use super::window;

    #[test]
    fn a_window_is_found_by_its_handle_while_there_is_one() {
        let ours = crate::unseen::window().addr();
        assert_eq!(window(ours).unwrap().ptr().addr(), ours);
        assert_eq!(window(0), None);
    }
}
