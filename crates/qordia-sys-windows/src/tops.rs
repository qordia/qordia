//! The windows of other programs, by the processes they belong to.

use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
use winsafe::{EnumWindows, HWND, RECT, co};

use crate::handle::handle;

/// The handles of the windows of `processes` that the user sees, less those that belong to another of
/// them, such as dialogs.
#[must_use]
pub fn windows_of(processes: &[u32]) -> Vec<usize> {
    let windows = tops(processes);
    windows.iter().map(|window| window.ptr().addr()).collect()
}

/// Asks the window whose handle is `window` to close, as Task Manager does. It may ask the user first, or
/// stay. Whether it was asked: one that waits for the answer to a dialog is not, as it takes nothing else
/// until then.
#[must_use]
pub fn ask_to_close(window: usize) -> bool {
    let window = handle(window);
    let takes_it = window.IsWindowEnabled();
    if takes_it {
        post_close(&window);
    }
    takes_it
}

/// Brings the window of `processes` that the user saw last to the front, and gives it the keyboard if
/// Windows lets this process. Whether they have a window.
#[must_use]
pub fn bring_to_front(processes: &[u32]) -> bool {
    let Some(window) = front(processes) else {
        return false;
    };
    if window.IsIconic() {
        // It does not wait for a program that hangs, and one that is gone needs nothing.
        let _asked = window.ShowWindowAsync(co::SW::RESTORE);
    }
    // A question that the window waits on, such as whether to save, comes with it.
    window
        .GetLastActivePopup()
        .unwrap_or(window)
        .SetForegroundWindow();
    true
}

/// The window of `processes` nearest to the front, of those that a user would go to if there are any: not
/// a palette, nor a helper that only counts as visible.
fn front(processes: &[u32]) -> Option<HWND> {
    let windows = tops(processes);
    let main = windows.iter().position(|window| {
        let style = window.style_ex();
        let aside = style.has(co::WS_EX::TOOLWINDOW) || style.has(co::WS_EX::NOACTIVATE);
        let empty = |it: RECT| it.left >= it.right || it.top >= it.bottom;
        !aside && !window.GetWindowRect().is_ok_and(empty)
    });
    windows.into_iter().nth(main.unwrap_or(0))
}

/// The windows of `processes` that the user sees, front to back, less those that belong to another of
/// them, such as dialogs. Some programs give their main window an owner that is never seen.
fn tops(processes: &[u32]) -> Vec<HWND> {
    let mut found = Vec::new();
    let listed = EnumWindows(|window| {
        let (_, process) = window.GetWindowThreadProcessId();
        let within = window.GetWindow(co::GW::OWNER);
        let within = within.is_ok_and(|owner| owner.IsWindowVisible());
        if processes.contains(&process) && window.IsWindowVisible() && !within {
            found.push(window);
        }
        true
    });
    debug_assert!(listed.is_ok(), "nothing ends the list early");
    found
}

#[allow(unsafe_code)]
fn post_close(window: &HWND) {
    // SAFETY: the call takes any handle, and the message carries no pointer.
    unsafe { PostMessageW(window.ptr(), WM_CLOSE, 0, 0) };
}

#[cfg(test)]
mod tests {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
    use winsafe::prelude::Handle;
    use winsafe::{AtomStr, HINSTANCE, IdMenu, MSG, POINT, PeekMessage, SIZE};

    use super::*;
    use crate::waiting::wait_until;

    /// A window off every screen, `wide` pixels wide and high, that `owner` owns if there is one.
    #[allow(unsafe_code)]
    fn window(style: co::WS, wide: i32, owner: Option<&HWND>) -> HWND {
        // SAFETY: the class is the system's own, whose procedure handles every message, and it takes no
        // parameter.
        let made = unsafe {
            HWND::CreateWindowEx(
                co::WS_EX::NoValue,
                AtomStr::from_str("STATIC"),
                None,
                co::WS::POPUP | style,
                POINT::with(-32_000, -32_000),
                SIZE::with(wide, wide),
                owner,
                IdMenu::None,
                &HINSTANCE::NULL,
                None,
            )
        };
        made.unwrap()
    }

    /// Whether `window` was asked to close, once each message to this thread is taken.
    fn was_asked(window: &HWND) -> bool {
        let mut message = MSG::default();
        let mut asked = false;
        while PeekMessage(&mut message, None, 0, 0, co::PM::REMOVE) {
            asked |= message.hwnd == *window && message.message == co::WM::CLOSE;
        }
        asked
    }

    /// Not a test: a program with a window, which ends well once that is asked to close. It is one of
    /// its own, as this one has the windows of other tests.
    #[test]
    #[ignore = "the test below starts it"]
    fn as_a_program() {
        let own = [std::process::id()];
        let unseen = window(co::WS::NoValue, 100, None);
        // Disabled, as one is while its dialog is open.
        let main = window(co::WS::VISIBLE | co::WS::DISABLED, 100, Some(&unseen));
        let dialog = window(co::WS::VISIBLE, 100, Some(&main));
        let helper = window(co::WS::VISIBLE, 0, None);
        assert_eq!(tops(&own).len(), 2, "the main window and the helper");
        assert_eq!(front(&own).as_ref(), Some(&main));
        let asks = |window: &HWND| ask_to_close(window.ptr().addr());
        assert!(asks(&helper) && was_asked(&helper));
        assert!(!asks(&main) && !was_asked(&main), "it has a dialog");
        helper.DestroyWindow().unwrap();
        dialog.DestroyWindow().unwrap();
        main.EnableWindow(true);
        wait_until(|| was_asked(&main));
    }

    #[test]
    fn the_windows_of_a_program_are_asked_to_close() {
        let mut program = Command::new(std::env::current_exe().unwrap());
        program.args(["--exact", "tops::tests::as_a_program", "--ignored"]);
        program.creation_flags(CREATE_NO_WINDOW);
        let mut program = program.stdout(Stdio::null()).spawn().unwrap();
        let processes = [program.id()];
        assert!(windows_of(&[]).is_empty() && !bring_to_front(&[]));
        wait_until(|| {
            // Its main window takes it only once the program has tried the others.
            for window in windows_of(&processes) {
                let _asked = ask_to_close(window);
            }
            program.try_wait().unwrap().is_some()
        });
        assert!(program.wait().unwrap().success());
        assert_eq!(windows_of(&processes), [], "it is gone");
    }
}
