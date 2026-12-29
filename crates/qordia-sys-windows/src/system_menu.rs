//! What the user picks in a window's system menu, of the items a program added to it.

use windows_sys::Win32::Foundation::WPARAM;
use windows_sys::Win32::UI::WindowsAndMessaging::{SC_SIZE, WM_SYSCOMMAND};

use crate::error::SysError;
use crate::subclass::{Listener, listen};

/// The bits of a system command that name it: the system keeps the others for itself.
const NAME: usize = 0xFFF0;

/// Tells `heard`, on this thread, each time the user picks an item that a program added to the system
/// menu of the window whose handle is `window`: its id, which is a multiple of 16 below 0xF000. In
/// place of whoever heard of them before, until the window is gone.
///
/// # Errors
///
/// [`SysError`] when there is no such window, or this thread did not make it.
pub fn on_system_menu(window: usize, heard: impl Fn(u16) + 'static) -> Result<(), SysError> {
    listen(window, Listener::Menu, move |(message, wide, _)| {
        let picked = (message == WM_SYSCOMMAND).then(|| added(wide)).flatten();
        picked.map(&heard).is_some()
    })
}

/// The id of the item that the system command `command` is for, if a program added it: the system's
/// own are at `SC_SIZE` and above.
fn added(command: WPARAM) -> Option<u16> {
    let id = u16::try_from(command & NAME).ok()?;
    (id > 0 && u32::from(id) < SC_SIZE).then_some(id)
}

#[cfg(test)]
mod tests {
    use core::cell::RefCell;
    use std::rc::Rc;

    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SC_CLOSE, SendMessageW};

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
}
