//! Lending the page of a window to another, which shows it as one of its tabs (ADR 0030).

use core::cell::Cell;
use core::ptr;
use std::rc::Rc;

use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC, ICoreWebView2Controller,
};
use windows::Win32::Foundation::{HWND as Container, RECT};
use windows_sys::Win32::Foundation::ERROR_INVALID_WINDOW_HANDLE;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    PostMessageW, SWP_NOACTIVATE, SWP_SHOWWINDOW, WINDOWPOS, WM_CONTEXTMENU, WM_SETFOCUS, WM_SIZE,
    WM_WINDOWPOSCHANGED, WM_WINDOWPOSCHANGING,
};
use winsafe::{HWND, HwndPlace, POINT, SIZE, co};

use crate::app_bar::Rect;
use crate::error::{SysError, failed, refused};
use crate::handle::handle;
use crate::subclass::{Listener, Message, given, listen};

/// The page of a window that another shows, until this drops: then it is back in its own window, if
/// there still is one. All of this happens on the thread that made the windows.
#[derive(Debug)]
pub struct Lent {
    page: ICoreWebView2Controller,
    /// The child window that wry keeps the page in.
    child: HWND,
    /// The window it belongs to.
    owner: HWND,
    /// Where it is in the window that has it, once it is anywhere there.
    at: Cell<Option<Rect>>,
    /// There for as long as the page is away.
    _away: Rc<()>,
}

/// Puts `page`, of the window `owner`, at `area` of the client area of the window `frame`, in pixels.
/// Neither the page nor anything in its place shows yet. Until it is back, nothing shows `owner` once it
/// is hidden.
///
/// # Errors
///
/// [`SysError`] when the system or WebView2 refuses, or `owner` does not have the page. It has it then
/// as before.
pub fn lend(
    page: &ICoreWebView2Controller,
    owner: usize,
    frame: usize,
    area: Rect,
) -> Result<Lent, SysError> {
    let child = child_of(owner, page)?;
    let away = Rc::new(());
    let is_away = Rc::downgrade(&away);
    listen(owner, Listener::Owner, move |message| {
        is_away.strong_count() > 0 && keeps_out(message)
    })?;
    // From here on it goes back as it drops, whatever fails.
    let lent = Lent {
        page: page.clone(),
        child,
        owner: handle(owner),
        at: Cell::new(None),
        _away: away,
    };
    lent.show(false)?;
    lent.child
        .SetParent(&handle(frame))
        .map_err(refused("SetParent"))?;
    lent.fit(area)?;
    Ok(lent)
}

impl Lent {
    /// Puts the page at `area` of the client area of the window that shows it, in pixels. With no room there,
    /// as while that window is minimised, the page keeps its size, as it does in a window of its own.
    ///
    /// # Errors
    ///
    /// [`SysError`] when the system or WebView2 refuses, as for a page that is gone.
    #[allow(unsafe_code)]
    pub fn fit(&self, area: Rect) -> Result<(), SysError> {
        let (width, height) = (area.right - area.left, area.bottom - area.top);
        if width <= 0 || height <= 0 {
            return Ok(());
        }
        if self.at.get() != Some(area) {
            self.place(area, width, height)?;
            self.at.set(Some(area));
        }
        // SAFETY: the call is on a reference that lives until it returns.
        unsafe { self.page.NotifyParentWindowPositionChanged() }.map_err(failed(
            "ICoreWebView2Controller::NotifyParentWindowPositionChanged",
        ))
    }

    #[allow(unsafe_code)]
    fn place(&self, area: Rect, width: i32, height: i32) -> Result<(), SysError> {
        self.child
            .SetWindowPos(
                HwndPlace::None,
                POINT::with(area.left, area.top),
                SIZE::with(width, height),
                co::SWP::NOACTIVATE | co::SWP::NOZORDER,
            )
            .map_err(refused("SetWindowPos"))?;
        let bounds = RECT {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        };
        // SAFETY: the call is on a reference that lives until it returns.
        unsafe { self.page.SetBounds(bounds) }.map_err(failed("ICoreWebView2Controller::SetBounds"))
    }

    /// Shows the page over all else in its window, or hides it, as a browser hides a tab behind another.
    ///
    /// # Errors
    ///
    /// [`SysError`] when the system or WebView2 refuses, as for a page that is gone.
    #[allow(unsafe_code)]
    pub fn show(&self, shown: bool) -> Result<(), SysError> {
        // SAFETY: the call is on a reference that lives until it returns.
        unsafe { self.page.SetIsVisible(shown) }
            .map_err(failed("ICoreWebView2Controller::SetIsVisible"))?;
        let (place, show) = if shown {
            (HwndPlace::Place(co::HWND_PLACE::TOP), co::SWP::SHOWWINDOW)
        } else {
            (HwndPlace::None, co::SWP::HIDEWINDOW | co::SWP::NOZORDER)
        };
        let stays = co::SWP::NOACTIVATE | co::SWP::NOMOVE | co::SWP::NOSIZE;
        self.child
            .SetWindowPos(place, POINT::default(), SIZE::default(), stays | show)
            .map_err(refused("SetWindowPos"))
    }

    /// Gives the page the keyboard.
    ///
    /// # Errors
    ///
    /// [`SysError`] when WebView2 refuses, as for a page that does not show.
    #[allow(unsafe_code)]
    pub fn focus(&self) -> Result<(), SysError> {
        // SAFETY: the call is on a reference that lives until it returns.
        unsafe {
            self.page
                .MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC)
        }
        .map_err(failed("ICoreWebView2Controller::MoveFocus"))
    }

    /// Whether the keyboard is in the page.
    #[must_use]
    pub fn has_keyboard(&self) -> bool {
        HWND::GetFocus().is_some_and(|focus| focus == self.child || self.child.IsChild(&focus))
    }

    /// Puts the page back in its own window, all over it.
    fn give_back(&self) -> Result<(), SysError> {
        self.child
            .SetParent(&self.owner)
            .map_err(refused("SetParent"))?;
        let whole = self
            .owner
            .GetClientRect()
            .map_err(refused("GetClientRect"))?;
        self.at.set(None);
        self.fit(Rect {
            right: whole.right,
            bottom: whole.bottom,
            ..Rect::default()
        })?;
        self.show(true)
    }
}

impl Drop for Lent {
    fn drop(&mut self) {
        if self.give_back().is_err() {
            // Its window is gone or about to go. wry leaves the child to end with that, and it is not in
            // there. This fails only if the child is gone too.
            self.child.DestroyWindow().ok();
        }
    }
}

/// Whether a window whose page is lent is not to get this message. It stays hidden, also where Tauri would
/// show it, as when its page was full screen and no longer is, and gets no keyboard, as when that begins.
#[allow(unsafe_code)]
fn keeps_out((message, _, long): Message) -> bool {
    if message == WM_WINDOWPOSCHANGING {
        // SAFETY: the message carries a `WINDOWPOS` of the system's own.
        if let Some(to) = unsafe { given::<WINDOWPOS>(long) } {
            to.flags = (to.flags & !SWP_SHOWWINDOW) | SWP_NOACTIVATE;
        }
    }
    // wry lays the page out for its own window at each of these.
    message == WM_SIZE
}

/// The child window of `owner` that has `page`.
#[allow(unsafe_code)]
fn child_of(owner: usize, page: &ICoreWebView2Controller) -> Result<HWND, SysError> {
    let mut child = Container::default();
    // SAFETY: the call is on a reference that lives until it returns, and `child` is ours.
    unsafe { page.ParentWindow(&raw mut child) }
        .map_err(failed("ICoreWebView2Controller::ParentWindow"))?;
    let child = handle(child.0.addr());
    let parent = child.GetParent().map_err(refused("GetParent"))?;
    if parent != handle(owner) {
        return Err(SysError {
            call: "GetParent",
            code: ERROR_INVALID_WINDOW_HANDLE,
        });
    }
    Ok(child)
}

/// What happened to a window that shows the pages of others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameNews {
    /// It has another place, size or scale, or began or ceased to show.
    Placed,
    /// It got the keyboard, which is for the page in front. It hears nothing of it itself, as its own
    /// webview would take it.
    Keyboard,
    /// Someone has [`ask_for_menu`] ask for a menu.
    Menu,
}

/// Has the window whose handle is `frame` hear [`FrameNews::Menu`] soon, on its own thread and out of
/// whatever that does now, as an open menu keeps it from ending that.
///
/// # Errors
///
/// [`SysError`] when there is no such window.
#[allow(unsafe_code)]
pub fn ask_for_menu(frame: usize) -> Result<(), SysError> {
    // SAFETY: the message carries no pointer, and the call answers 0 for a handle that names no window.
    let posted = unsafe { PostMessageW(ptr::without_provenance_mut(frame), WM_CONTEXTMENU, 0, 0) };
    if posted == 0 {
        return Err(SysError::last("PostMessage"));
    }
    Ok(())
}

/// Tells `heard`, on this thread, what happens to the window whose handle is `frame`, in place of whoever
/// heard of it before, until the window is gone.
///
/// # Errors
///
/// [`SysError`] when there is no such window, or this thread did not make it.
pub fn on_frame(frame: usize, heard: impl Fn(FrameNews) + 'static) -> Result<(), SysError> {
    listen(
        frame,
        Listener::Frame,
        move |(message, wide, _)| match message {
            WM_WINDOWPOSCHANGED => {
                heard(FrameNews::Placed);
                false
            }
            WM_SETFOCUS => {
                heard(FrameNews::Keyboard);
                true
            }
            // The system's own names the window that the user clicked in.
            WM_CONTEXTMENU if wide == 0 => {
                heard(FrameNews::Menu);
                true
            }
            _ => false,
        },
    )
}

#[cfg(test)]
pub(crate) mod tests;
