//! Hearing of a window's messages before the window does.

use core::cell::RefCell;
use core::ptr;
use std::collections::BTreeMap;
use std::rc::Rc;

use windows_sys::Win32::Foundation::{ERROR_INVALID_THREAD_ID, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowThreadProcessId, ISMEX_NOSEND, InSendMessageEx, WM_NCDESTROY,
};

use crate::error::SysError;

/// Our subclasses of a window, by their ids among those of the libraries that made it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Listener {
    /// Of its system menu.
    Menu = 0x514F,
    /// Of what the user drags.
    Drag = 0x5150,
    /// Of a window whose page another shows.
    Owner = 0x5151,
    /// Of a window that shows the pages of others.
    Frame = 0x5152,
}

/// A message that a window gets: what it is, and its two parameters.
pub(crate) type Message = (u32, WPARAM, LPARAM);

/// Told of each message, and answers whether the window is not to get it.
type Heard = Rc<dyn Fn(Message) -> bool>;

thread_local! {
    /// Who hears of the messages of this thread's windows, by the window's handle and the subclass.
    /// Held only to read or write it.
    static HEARING: RefCell<BTreeMap<(usize, usize), Heard>> = const { RefCell::new(BTreeMap::new()) };
}

/// Tells `heard`, on this thread, of each message of the window whose handle is `window`, in place of
/// whoever heard of them as `listener` before, until the window is gone. The window does not get one
/// that `heard` answers true to.
///
/// # Errors
///
/// [`SysError`] when there is no such window, or this thread did not make it.
#[allow(unsafe_code)]
pub(crate) fn listen(
    window: usize,
    listener: Listener,
    heard: impl Fn(Message) -> bool + 'static,
) -> Result<(), SysError> {
    let handle: HWND = ptr::without_provenance_mut(window);
    // SAFETY: the call takes any handle and answers 0 for one that names no window. It takes null for
    // the process id, which we do not want.
    let made_by = unsafe { GetWindowThreadProcessId(handle, ptr::null_mut()) };
    // SAFETY: the call takes nothing and cannot fail.
    if made_by != unsafe { GetCurrentThreadId() } {
        return Err(SysError {
            call: "SetWindowSubclass",
            code: ERROR_INVALID_THREAD_ID,
        });
    }
    let id = listener as usize;
    // SAFETY: the window is of this thread, and `hear` is a subclass procedure that lives as long as
    // the program and takes no data. For a window that has it, nothing changes.
    if unsafe { SetWindowSubclass(handle, Some(hear), id, 0) } == 0 {
        return Err(SysError::last("SetWindowSubclass"));
    }
    // Dropped once the map is free again, as what it holds may do anything as it goes.
    drop(HEARING.with_borrow_mut(|hearing| hearing.insert((window, id), Rc::new(heard))));
    Ok(())
}

/// What `long`, the parameter of the message that this thread is at, points to, unless another thread
/// sent it.
///
/// # Safety
///
/// The message is one that only the system sends from this thread, with a `T` of its own that nothing
/// else uses until the window has had the message. The caller keeps the answer no longer.
#[allow(unsafe_code)]
pub(crate) unsafe fn given<'a, T>(long: LPARAM) -> Option<&'a mut T> {
    let at: *mut T = ptr::with_exposed_provenance_mut(long.cast_unsigned());
    // SAFETY: the call takes null, and says who sent the message that this thread is at.
    if unsafe { InSendMessageEx(ptr::null()) } != ISMEX_NOSEND {
        return None;
    }
    // SAFETY: the caller vouches for what is there, unless it is null.
    unsafe { at.as_mut() }
}

/// The subclass procedure, which the system calls on the window's thread.
#[allow(unsafe_code)]
unsafe extern "system" fn hear(
    window: HWND,
    message: u32,
    wide: WPARAM,
    long: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    let at = (window.addr(), id);
    // Out of the map first, as it may end the window or have another take its place.
    let heard = HEARING.with_borrow(|hearing| hearing.get(&at).map(Rc::clone));
    if heard.is_some_and(|heard| heard((message, wide, long))) {
        return 0;
    }
    if message == WM_NCDESTROY {
        drop(HEARING.with_borrow_mut(|hearing| hearing.remove(&at)));
        // SAFETY: the window is of this thread and has the subclass, which nothing uses after this, its
        // last message.
        unsafe { RemoveWindowSubclass(window, Some(hear), id) };
    }
    // SAFETY: these are the arguments the system called with.
    unsafe { DefSubclassProc(window, message, wide, long) }
}

#[cfg(test)]
mod tests {
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyWindow, SendMessageW, WM_NULL};

    use super::*;
    use crate::unseen::window;

    #[test]
    #[allow(unsafe_code)]
    fn whoever_listens_may_end_the_window() {
        let window = window();
        let at = window.addr();
        let ends = move |(message, ..): Message| {
            if message != WM_NULL {
                return false;
            }
            // SAFETY: the window is ours, and of this thread.
            let ended = unsafe { DestroyWindow(ptr::without_provenance_mut(at)) };
            assert_ne!(ended, 0);
            true
        };
        listen(at, Listener::Menu, ends).unwrap();
        // SAFETY: the window is ours, and the message carries no pointer.
        unsafe { SendMessageW(window, WM_NULL, 0, 0) };
        let gone = listen(at, Listener::Menu, |_| false).unwrap_err();
        assert_eq!(gone.code, ERROR_INVALID_THREAD_ID);
    }

    #[test]
    fn a_window_of_another_thread_is_refused() {
        let at = window().addr();
        let other = std::thread::spawn(move || listen(at, Listener::Drag, |_| false));
        assert_eq!(
            other.join().unwrap().unwrap_err().code,
            ERROR_INVALID_THREAD_ID
        );
    }
}
