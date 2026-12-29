//! A window's system menu: when it opens, and what the user picks of the items a program added to it.

use windows_sys::Win32::Foundation::WPARAM;
use windows_sys::Win32::UI::WindowsAndMessaging::{SC_SIZE, WM_INITMENUPOPUP, WM_SYSCOMMAND};

use crate::error::SysError;
use crate::handle::handle;
use crate::subclass::{Listener, listen};

/// The bits of a system command that name it: the system keeps the others for itself.
const NAME: usize = 0xFFF0;

/// What happens to the system menu of a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemMenu {
    /// It is about to open, and may still change.
    Opens,
    /// The user picked the item of this id, which a program added: a multiple of 16 below 0xF000.
    Picked(u16),
}

/// Tells `heard`, on this thread, what happens to the system menu of the window whose handle is `window`,
/// in place of whoever heard of it before, until the window is gone.
///
/// # Errors
///
/// [`SysError`] when there is no such window, or this thread did not make it.
pub fn on_system_menu(window: usize, heard: impl Fn(SystemMenu) + 'static) -> Result<(), SysError> {
    // The window has a menu of its own from the first time that a program asks for it.
    let menu = system_menu(window);
    listen(
        window,
        Listener::Menu,
        move |(message, wide, _)| match message {
            WM_INITMENUPOPUP if menu == Some(wide) => {
                heard(SystemMenu::Opens);
                false
            }
            WM_SYSCOMMAND => {
                let picked = added(wide).map(SystemMenu::Picked);
                picked.map(&heard).is_some()
            }
            _ => false,
        },
    )
}

/// The handle of the system menu of `window`, if it has one.
fn system_menu(window: usize) -> Option<usize> {
    let menu = handle(window).GetSystemMenu(false)?;
    Some(menu.ptr().addr())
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
    fn send(window: HWND, message: u32, wide: usize) {
        // SAFETY: the window is ours, and neither message carries a pointer.
        unsafe { SendMessageW(window, message, wide, 0) };
    }

    #[test]
    fn the_last_to_listen_hears_of_the_menu_until_the_window_goes() {
        let window = window();
        let (first, second) = (Rc::new(RefCell::default()), Rc::new(RefCell::default()));
        let into = |heard: &Rc<RefCell<Vec<SystemMenu>>>| {
            let heard = Rc::clone(heard);
            move |what| heard.borrow_mut().push(what)
        };
        on_system_menu(window.addr(), into(&first)).unwrap();
        // The system may use the last four bits.
        send(window, WM_SYSCOMMAND, 0x0113);
        on_system_menu(window.addr(), into(&second)).unwrap();
        assert_eq!(Rc::strong_count(&first), 1, "it is told no more");
        let menu = system_menu(window.addr()).unwrap();
        // Another menu, which is within this one.
        for opened in [menu, menu + 1] {
            send(window, WM_INITMENUPOPUP, opened);
        }
        for command in [0x0120, 0, SC_CLOSE as usize] {
            send(window, WM_SYSCOMMAND, command);
        }
        assert_eq!(*first.borrow(), [SystemMenu::Picked(0x0110)]);
        assert_eq!(
            *second.borrow(),
            [SystemMenu::Opens, SystemMenu::Picked(0x0120)]
        );
        assert_eq!(Rc::strong_count(&second), 1, "the system closed the window");
    }
}
