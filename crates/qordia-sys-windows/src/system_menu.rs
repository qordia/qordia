//! What the user picks in a window's system menu, of the items a program added to it.

use core::cell::RefCell;
use core::ptr;
use std::collections::BTreeMap;
use std::rc::Rc;

use windows_sys::Win32::Foundation::{ERROR_INVALID_THREAD_ID, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowThreadProcessId, SC_SIZE, WM_NCDESTROY, WM_SYSCOMMAND,
};

use crate::error::SysError;

/// Our subclass of a window, among those of the libraries that made it.
const OURS: usize = 0x514F;
/// The bits of a system command that name it: the system keeps the others for itself.
const NAME: usize = 0xFFF0;

/// Who hears of what is picked in each window, by the window's handle.
type Hearing = BTreeMap<usize, Rc<dyn Fn(u16)>>;

thread_local! {
    /// Those of the windows of this thread. Held only to read or write it.
    static HEARING: RefCell<Hearing> = const { RefCell::new(BTreeMap::new()) };
}

/// Tells `heard`, on this thread, each time the user picks an item that a program added to the system
/// menu of the window whose handle is `window`: its id, which is a multiple of 16 below 0xF000. In
/// place of whoever heard of them before, until the window is gone.
///
/// # Errors
///
/// [`SysError`] when there is no such window, or this thread did not make it.
#[allow(unsafe_code)]
pub fn on_system_menu(window: usize, heard: impl Fn(u16) + 'static) -> Result<(), SysError> {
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
    // SAFETY: the window is of this thread, and `hear` is a subclass procedure that lives as long as
    // the program and takes no data. For a window that has it, nothing changes.
    if unsafe { SetWindowSubclass(handle, Some(hear), OURS, 0) } == 0 {
        return Err(SysError::last("SetWindowSubclass"));
    }
    HEARING.with_borrow_mut(|hearing| hearing.insert(window, Rc::new(heard)));
    Ok(())
}

/// The subclass procedure, which the system calls on the window's thread.
#[allow(unsafe_code)]
unsafe extern "system" fn hear(
    window: HWND,
    message: u32,
    wide: WPARAM,
    long: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    let at = window.addr();
    if message == WM_SYSCOMMAND
        && let Some(id) = added(wide)
    {
        // Out of the map first, as it may end the window or have another take its place.
        let heard = HEARING.with_borrow(|hearing| hearing.get(&at).map(Rc::clone));
        if let Some(heard) = heard {
            heard(id);
            return 0;
        }
    }
    if message == WM_NCDESTROY {
        // Dropped once the map is free again, as what it holds may do anything as it goes.
        drop(HEARING.with_borrow_mut(|hearing| hearing.remove(&at)));
        // SAFETY: the window is of this thread and has the subclass, which nothing uses after this, its
        // last message.
        unsafe { RemoveWindowSubclass(window, Some(hear), OURS) };
    }
    // SAFETY: these are the arguments the system called with.
    unsafe { DefSubclassProc(window, message, wide, long) }
}

/// The id of the item that the system command `command` is for, if a program added it: the system's
/// own are at `SC_SIZE` and above.
fn added(command: WPARAM) -> Option<u16> {
    let id = u16::try_from(command & NAME).ok()?;
    (id > 0 && u32::from(id) < SC_SIZE).then_some(id)
}

#[cfg(test)]
mod tests {
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyWindow, SC_CLOSE, SendMessageW};

    use super::*;
    use crate::unseen::window;

    #[allow(unsafe_code)]
    fn pick(window: HWND, command: usize) {
        // SAFETY: the window is ours, and the message carries no pointer.
        unsafe { SendMessageW(window, WM_SYSCOMMAND, command, 0) };
    }

    #[test]
    fn the_last_to_listen_hears_of_added_items_until_the_window_goes() {
        let window = window();
        let (first, second) = (Rc::new(RefCell::default()), Rc::new(RefCell::default()));
        let into = |ids: &Rc<RefCell<Vec<u16>>>| {
            let ids = Rc::clone(ids);
            move |id| ids.borrow_mut().push(id)
        };
        on_system_menu(window.addr(), into(&first)).unwrap();
        // The system may use the last four bits.
        pick(window, 0x0113);
        on_system_menu(window.addr(), into(&second)).unwrap();
        assert_eq!(Rc::strong_count(&first), 1, "it is told no more");
        for command in [0x0120, 0, SC_CLOSE as usize] {
            pick(window, command);
        }
        assert_eq!(
            (&*first.borrow(), &*second.borrow()),
            (&vec![0x0110], &vec![0x0120])
        );
        assert_eq!(Rc::strong_count(&second), 1, "the system closed the window");
    }

    #[test]
    #[allow(unsafe_code)]
    fn whoever_listens_may_end_the_window() {
        let window = window();
        let at = window.addr();
        let ends = move |_| {
            // SAFETY: the window is ours, and of this thread.
            let ended = unsafe { DestroyWindow(ptr::without_provenance_mut(at)) };
            assert_ne!(ended, 0);
        };
        on_system_menu(at, ends).unwrap();
        pick(window, 0x0100);
        let gone = on_system_menu(at, drop).unwrap_err();
        assert_eq!(gone.code, ERROR_INVALID_THREAD_ID);
    }

    #[test]
    fn a_window_of_another_thread_is_refused() {
        let at = window().addr();
        let other = std::thread::spawn(move || on_system_menu(at, drop));
        assert_eq!(
            other.join().unwrap().unwrap_err().code,
            ERROR_INVALID_THREAD_ID
        );
    }
}
