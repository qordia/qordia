//! WebView2's environment, made here rather than by wry so that the crash dumps of a desk's
//! webviews stay on this computer, where the runtime collects them, and are not sent to
//! Microsoft.

use std::mem::ManuallyDrop;
use std::path::Path;
use std::sync::mpsc;
use std::thread::{self, ThreadId};

use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PDF_TOOLBAR_ITEMS_NONE, COREWEBVIEW2_PDF_TOOLBAR_ITEMS_PRINT,
    COREWEBVIEW2_PDF_TOOLBAR_ITEMS_SAVE, COREWEBVIEW2_PDF_TOOLBAR_ITEMS_SAVE_AS,
    COREWEBVIEW2_PREFERRED_COLOR_SCHEME_AUTO, COREWEBVIEW2_SCROLLBAR_STYLE_DEFAULT,
    CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2_13, ICoreWebView2Controller,
    ICoreWebView2CreateCoreWebView2EnvironmentCompletedHandler, ICoreWebView2Environment,
    ICoreWebView2Environment10, ICoreWebView2EnvironmentOptions, ICoreWebView2Settings7,
};
use webview2_com::{
    ContainsFullScreenElementChangedEventHandler, CoreWebView2EnvironmentOptions,
    CreateCoreWebView2EnvironmentCompletedHandler,
};
use windows_core::{BOOL, HRESULT, HSTRING, Interface, PCWSTR};
use windows_sys::Win32::Foundation::E_POINTER;
use windows_sys::Win32::Globalization::{
    GetUserDefaultUILanguage, LCIDToLocaleName, LOCALE_ALLOW_NEUTRAL_NAMES,
};
use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows_sys::Win32::System::SystemServices::LOCALE_NAME_MAX_LENGTH;

use crate::error::{SysError, failed};

/// The arguments wry gives WebView2 when it makes the environment itself: no mini menu over
/// selected text, and no SmartScreen.
const BROWSER_ARGUMENTS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection";

/// A WebView2 environment, made on the thread that runs the windows' messages, to make webviews
/// in there, and that thread.
#[derive(Debug)]
pub struct WebViewEnvironment {
    com: ManuallyDrop<ICoreWebView2Environment>,
    thread: ThreadId,
}

// SAFETY: WebView2 answers calls to an environment on the thread that made it only. Elsewhere this
// type makes none: `com` only adds a reference, which WebView2 counts atomically, for a webview to
// be made in on that thread. It releases its own reference on that thread only (see `Drop`), so
// while it lives, a reference released on another thread is never the last one, which would
// destroy the environment there.
#[allow(unsafe_code)]
unsafe impl Send for WebViewEnvironment {}

impl Drop for WebViewEnvironment {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        // Elsewhere, it is left alive until the process ends.
        if thread::current().id() == self.thread {
            // SAFETY: `com` is not used again.
            unsafe { ManuallyDrop::drop(&mut self.com) }
        }
    }
}

impl WebViewEnvironment {
    /// The environment of the webviews that keep their data in `data_folder`, set as wry sets it,
    /// with crash reports kept on this computer and, with `single_sign_on`, pages signed in with
    /// the account the user is logged on to Windows with. On the thread that runs the windows'
    /// messages only: it runs them while it waits for WebView2.
    ///
    /// # Errors
    ///
    /// [`SysError`] when WebView2 cannot make the environment, as when it is not installed, or is
    /// older than 101 and has no profiles: wry would then put every webview in the same one.
    pub fn new(data_folder: &Path, single_sign_on: bool) -> Result<Self, SysError> {
        let made = make(data_folder, &options(single_sign_on))
            .map_err(failed("CreateCoreWebView2EnvironmentWithOptions"))?;
        made.cast::<ICoreWebView2Environment10>()
            .map_err(failed("ICoreWebView2Environment10"))?;
        Ok(Self {
            com: ManuallyDrop::new(made),
            thread: thread::current().id(),
        })
    }

    /// Another reference to the environment, for a webview to be made in, on the thread that made
    /// it. Keep this until then, and drop it there.
    #[must_use]
    pub fn com(&self) -> ICoreWebView2Environment {
        ICoreWebView2Environment::clone(&self.com)
    }
}

/// Makes the environment, running the thread's messages until WebView2 answers.
fn make(
    data_folder: &Path,
    options: &ICoreWebView2EnvironmentOptions,
) -> webview2_com::Result<ICoreWebView2Environment> {
    join_apartment();
    let (made, done) = mpsc::sync_channel(1);
    let handler = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
        move |code, environment| {
            // WebView2 may say it made an environment, but give none.
            let given = code.and_then(|()| environment.ok_or_else(|| HRESULT(E_POINTER).into()));
            // The receiver waits below, so the send cannot fail; if it did, nothing waits.
            made.send(given).ok();
            Ok(())
        },
    ));
    create(data_folder, options, &handler)?;
    Ok(webview2_com::wait_with_pump(done)??)
}

/// Has the pages in the profile of `webview` see the system's `prefers-color-scheme`, and not that
/// of the window they are in.
///
/// # Errors
///
/// [`SysError`] when WebView2 refuses, as while the webview closes.
#[allow(unsafe_code)]
pub fn follow_system_scheme(webview: &ICoreWebView2Controller) -> Result<(), SysError> {
    // SAFETY: each call is on a reference that lives until it returns, and WebView2 refuses those
    // on a thread other than the one that made the webview.
    let set = unsafe {
        webview
            .CoreWebView2()
            .and_then(|webview| webview.cast::<ICoreWebView2_13>())
            .and_then(|webview| webview.Profile())
            .and_then(|profile| {
                profile.SetPreferredColorScheme(COREWEBVIEW2_PREFERRED_COLOR_SCHEME_AUTO)
            })
    };
    set.map_err(failed("ICoreWebView2Profile::SetPreferredColorScheme"))
}

/// Takes away the menu WebView2 shows on a right click, and the buttons of its PDF viewer that
/// print, with `print`, and that save, with `save`. It counts from the next page of `webview` on, and
/// for the buttons in every webview of its profile.
///
/// # Errors
///
/// [`SysError`] when WebView2 refuses, as one older than 102, which cannot hide the buttons.
#[allow(unsafe_code)]
pub fn hide_browser_controls(
    webview: &ICoreWebView2Controller,
    print: bool,
    save: bool,
) -> Result<(), SysError> {
    let mut hidden = COREWEBVIEW2_PDF_TOOLBAR_ITEMS_NONE;
    if print {
        hidden |= COREWEBVIEW2_PDF_TOOLBAR_ITEMS_PRINT;
    }
    if save {
        hidden |= COREWEBVIEW2_PDF_TOOLBAR_ITEMS_SAVE | COREWEBVIEW2_PDF_TOOLBAR_ITEMS_SAVE_AS;
    }
    // SAFETY: each call is on a reference that lives until it returns, and WebView2 refuses those
    // on a thread other than the one that made the webview.
    let set = unsafe {
        webview
            .CoreWebView2()
            .and_then(|webview| webview.Settings())
            .and_then(|settings| {
                settings.SetAreDefaultContextMenusEnabled(false)?;
                let settings = settings.cast::<ICoreWebView2Settings7>()?;
                settings.SetHiddenPdfToolbarItems(hidden)
            })
    };
    set.map_err(failed("ICoreWebView2Settings7::SetHiddenPdfToolbarItems"))
}

/// Tells `heard`, on the thread that made `webview`, each time its page puts something on the full screen,
/// or no longer has anything there, and which of the two.
///
/// # Errors
///
/// [`SysError`] when WebView2 refuses, as while the webview closes.
#[allow(unsafe_code)]
pub fn on_full_screen(
    webview: &ICoreWebView2Controller,
    heard: impl Fn(bool) + 'static,
) -> Result<(), SysError> {
    let handler =
        ContainsFullScreenElementChangedEventHandler::create(Box::new(move |webview, _| {
            let mut is_full = BOOL::default();
            if let Some(webview) = webview {
                // SAFETY: `webview` lives until the handler returns, and `is_full` is ours.
                unsafe { webview.ContainsFullScreenElement(&raw mut is_full)? };
                heard(is_full.as_bool());
            }
            Ok(())
        }));
    let mut token = 0;
    // SAFETY: each call is on a reference that lives until it returns, and `token` is ours. WebView2
    // holds its own reference to the handler until the webview goes, and calls it on this thread.
    let added = unsafe {
        webview.CoreWebView2().and_then(|webview| {
            webview.add_ContainsFullScreenElementChanged(&handler, &raw mut token)
        })
    };
    added.map_err(failed(
        "ICoreWebView2::add_ContainsFullScreenElementChanged",
    ))
}

/// Makes this thread a single-threaded COM apartment, as WebView2 needs, unless it is one already;
/// wry does the same before it makes a webview.
#[allow(unsafe_code)]
fn join_apartment() {
    // SAFETY: no pointer is passed. A thread already in an apartment keeps it, which is all
    // the call can do then, so its result is not needed.
    let _joined =
        unsafe { CoInitializeEx(core::ptr::null(), COINIT_APARTMENTTHREADED.cast_unsigned()) };
}

/// Options as wry sets them, with crash reports kept here, and `single_sign_on`.
#[allow(unsafe_code)]
fn options(single_sign_on: bool) -> ICoreWebView2EnvironmentOptions {
    let options = CoreWebView2EnvironmentOptions::default();
    // SAFETY: the setters only store their values in `options`, which is ours.
    unsafe {
        options.set_additional_browser_arguments(BROWSER_ARGUMENTS.to_owned());
        options.set_are_browser_extensions_enabled(false);
        options.set_language(language());
        options.set_scroll_bar_style(COREWEBVIEW2_SCROLLBAR_STYLE_DEFAULT);
        options.set_is_custom_crash_reporting_enabled(true);
        options.set_allow_single_sign_on_using_os_primary_account(single_sign_on);
    }
    options.into()
}

/// Starts making the environment, which `handler` hears of.
#[allow(unsafe_code)]
fn create(
    data_folder: &Path,
    options: &ICoreWebView2EnvironmentOptions,
    handler: &ICoreWebView2CreateCoreWebView2EnvironmentCompletedHandler,
) -> windows_core::Result<()> {
    let folder = HSTRING::from(data_folder);
    // SAFETY: every argument lives until the call returns, and WebView2 holds its own references
    // to the options and the handler for as long as it needs them. The null browser folder asks
    // for the installed runtime, as wry does.
    unsafe { CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &folder, options, handler) }
}

/// The user's language for the interface, such as `en-GB`, as wry finds it.
#[allow(unsafe_code)]
fn language() -> String {
    let mut name = [0_u16; LOCALE_NAME_MAX_LENGTH as usize];
    // SAFETY: no arguments.
    let id = unsafe { GetUserDefaultUILanguage() };
    // SAFETY: `name` holds `LOCALE_NAME_MAX_LENGTH` units, which is all the call writes.
    let written = unsafe {
        LCIDToLocaleName(
            u32::from(id),
            name.as_mut_ptr(),
            LOCALE_NAME_MAX_LENGTH.cast_signed(),
            LOCALE_ALLOW_NEUTRAL_NAMES,
        )
    };
    // `written` counts the NUL, and is 0 on failure.
    let length = usize::try_from(written).unwrap_or(0).saturating_sub(1);
    String::from_utf16_lossy(name.get(..length).unwrap_or_default())
}
