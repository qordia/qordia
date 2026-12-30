use core::cell::RefCell;
use core::num::NonZeroIsize;

use windows_sys::Win32::UI::WindowsAndMessaging::SendMessageW;
use winsafe::prelude::Handle;
use winsafe::{AtomStr, HINSTANCE, IdMenu, WINDOWPLACEMENT};
use wry::raw_window_handle::{RawWindowHandle, Win32WindowHandle, WindowHandle};
use wry::{WebView, WebViewBuilder, WebViewExtWindows};

use super::*;

/// A window of `width` by `height` pixels.
#[allow(unsafe_code)]
pub(crate) fn window(width: i32, height: i32) -> HWND {
    // SAFETY: the class is the system's own, whose procedure handles every message, and it takes no
    // parameter.
    let made = unsafe {
        HWND::CreateWindowEx(
            co::WS_EX::TOOLWINDOW | co::WS_EX::NOACTIVATE,
            AtomStr::from_str("STATIC"),
            None,
            co::WS::POPUP,
            POINT::with(20, 30),
            SIZE::with(width, height),
            None,
            IdMenu::None,
            &HINSTANCE::NULL,
            None,
        )
    };
    let window = made.unwrap();
    window.ShowWindow(co::SW::SHOWNOACTIVATE);
    window
}

/// A webview all over `owner`, made as Tauri makes one.
#[allow(unsafe_code)]
fn webview(owner: &HWND) -> WebView {
    let handle = NonZeroIsize::new(owner.ptr().addr().cast_signed()).unwrap();
    let handle = RawWindowHandle::Win32(Win32WindowHandle::new(handle));
    // SAFETY: the window outlives this borrow of its handle, which ends as this returns.
    let owner = unsafe { WindowHandle::borrow_raw(handle) };
    WebViewBuilder::new()
        .with_html("<p>A page.")
        .build(&owner)
        .unwrap()
}

/// Where `child` is in the window it is in, and whether it shows.
fn place(child: &HWND) -> (Rect, bool) {
    let parent = child.GetParent().unwrap();
    let (place, corner) = (
        child.GetWindowRect().unwrap(),
        parent.GetWindowRect().unwrap(),
    );
    let place = Rect {
        left: place.left - corner.left,
        top: place.top - corner.top,
        right: place.right - corner.left,
        bottom: place.bottom - corner.top,
    };
    (place, child.IsWindowVisible())
}

/// The size WebView2 gives `page`.
#[allow(unsafe_code)]
fn size(page: &ICoreWebView2Controller) -> (i32, i32) {
    let mut bounds = RECT::default();
    // SAFETY: the call is on a reference that lives until it returns, and `bounds` is ours.
    unsafe { page.Bounds(&raw mut bounds) }.unwrap();
    (bounds.right - bounds.left, bounds.bottom - bounds.top)
}

fn resize(window: &HWND, width: i32, height: i32) {
    let flags = co::SWP::NOACTIVATE | co::SWP::NOZORDER | co::SWP::NOMOVE;
    window
        .SetWindowPos(
            HwndPlace::None,
            POINT::default(),
            SIZE::with(width, height),
            flags,
        )
        .unwrap();
}

const fn area(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
    Rect {
        left,
        top,
        right,
        bottom,
    }
}

/// Fails if a new version of wry no longer keeps a page in a child window of its own, or lays it out at
/// other times.
#[test]
fn another_window_shows_a_page_until_it_goes_back() {
    let (owner, frame) = (window(300, 200), window(400, 350));
    let (at, to) = (owner.ptr().addr(), frame.ptr().addr());
    let webview = webview(&owner);
    let page = webview.controller();
    let below = area(0, 40, 400, 350);

    let lent = lend(&page, at, to, below).unwrap();
    let child = handle(lent.child.ptr().addr());
    assert_eq!(child.GetParent().unwrap(), frame);
    assert_eq!((place(&child), size(&page)), ((below, false), (400, 310)));
    // Nor is it the owner's to lend while it is away.
    assert!(lend(&page, at, to, below).is_err());

    lent.show(true).unwrap();
    owner.ShowWindow(co::SW::HIDE);
    resize(&owner, 500, 400);
    assert_eq!((place(&child), size(&page)), ((below, true), (400, 310)));
    lent.fit(area(0, 50, 200, 100)).unwrap();
    assert_eq!(place(&child), (area(0, 50, 200, 100), true));
    assert_eq!(size(&page), (200, 50));
    // As the frame is while it is minimised.
    lent.fit(area(0, 0, 0, 0)).unwrap();
    assert_eq!(size(&page), (200, 50));

    drop(lent);
    owner.ShowWindow(co::SW::SHOWNOACTIVATE);
    assert_eq!(child.GetParent().unwrap(), owner);
    let whole = (area(0, 0, 500, 400), true);
    assert_eq!((place(&child), size(&page)), (whole, (500, 400)));
    // wry lays it out again.
    resize(&owner, 320, 240);
    assert_eq!(size(&page), (320, 240));
}

#[test]
fn a_window_whose_page_is_lent_stays_hidden_and_leaves_nothing_as_it_ends() {
    let (owner, frame) = (window(300, 200), window(400, 350));
    let webview = webview(&owner);
    let (at, to) = (owner.ptr().addr(), frame.ptr().addr());
    let lent = lend(&webview.controller(), at, to, area(0, 0, 400, 350)).unwrap();
    let child = handle(lent.child.ptr().addr());

    owner.ShowWindow(co::SW::HIDE);
    // As Tauri does when the page of a window goes full screen and back.
    let mut placement = WINDOWPLACEMENT::default();
    owner.GetWindowPlacement(&mut placement).unwrap();
    resize(&owner, 900, 700);
    owner.SetWindowPlacement(&placement).unwrap();
    assert!(!owner.IsWindowVisible());

    owner.DestroyWindow().unwrap();
    drop(webview);
    assert!(child.IsWindow());
    drop(lent);
    assert!(!child.IsWindow());
    assert!(frame.IsWindow());
}

#[test]
#[allow(unsafe_code)]
fn a_frame_tells_of_its_place_and_keeps_the_keyboard_from_its_webview() {
    let frame = crate::unseen::window();
    let told = Rc::new(RefCell::new(Vec::new()));
    let tell = Rc::clone(&told);
    on_frame(frame.addr(), move |news| tell.borrow_mut().push(news)).unwrap();
    // SAFETY: the window is ours, and the message carries no pointer.
    unsafe { SendMessageW(frame, WM_SETFOCUS, 0, 0) };
    assert_eq!(*told.borrow(), [FrameNews::Keyboard]);
    resize(&handle(frame.addr()), 50, 60);
    assert_eq!(*told.borrow(), [FrameNews::Keyboard, FrameNews::Placed]);
}
