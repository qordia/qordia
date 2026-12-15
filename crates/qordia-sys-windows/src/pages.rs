//! Which processes run the pages of which webviews.

use webview2_com::GetProcessExtendedInfosCompletedHandler;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PROCESS_KIND, COREWEBVIEW2_PROCESS_KIND_RENDERER, ICoreWebView2_20,
    ICoreWebView2Controller, ICoreWebView2Environment, ICoreWebView2Environment13,
    ICoreWebView2FrameInfo, ICoreWebView2FrameInfo2, ICoreWebView2ProcessExtendedInfo,
    ICoreWebView2ProcessExtendedInfoCollection,
};
use windows_core::{BOOL, Interface, Result};

use crate::error::{SysError, failed};

/// The most processes and frames of each that are read, and how deep a frame may be.
const MOST: u32 = 1000;

/// A process that runs a page, or a frame of it.
#[derive(Clone, Copy, Debug)]
pub struct PageProcess {
    /// The main frame of the page, as [`main_frame`] gives it.
    pub page: u32,
    /// The id of the process.
    pub process: u32,
}

/// The id of the main frame of what `webview` shows. It stays the same as the webview goes from page
/// to page.
///
/// # Errors
///
/// [`SysError`] when WebView2 refuses, as on a thread other than the one that made the webview, or is
/// too old to tell.
#[allow(unsafe_code)]
pub fn main_frame(webview: &ICoreWebView2Controller) -> core::result::Result<u32, SysError> {
    let mut frame = 0;
    // SAFETY: each call is on a reference that lives until it returns, and `frame` is ours.
    let told = unsafe {
        webview
            .CoreWebView2()
            .and_then(|webview| webview.cast::<ICoreWebView2_20>())
            .and_then(|webview| webview.FrameId(&raw mut frame))
    };
    told.map_err(failed("ICoreWebView2_20::FrameId"))?;
    Ok(frame)
}

/// Tells `heard`, on this thread, the processes that run the pages of every webview that shares the
/// browser process of `environment`, or nothing when WebView2 cannot tell. Pages of one site in one
/// profile may share a process, and a frame of another site has its own.
///
/// # Errors
///
/// [`SysError`] when WebView2 refuses, as on a thread other than the one that made the environment, or
/// is too old to tell.
#[allow(unsafe_code)]
pub fn page_processes(
    environment: &ICoreWebView2Environment,
    heard: impl FnOnce(Vec<PageProcess>) + 'static,
) -> core::result::Result<(), SysError> {
    let handler = GetProcessExtendedInfosCompletedHandler::create(Box::new(move |_, processes| {
        if let Some(processes) = processes {
            heard(running(&processes)?);
        }
        Ok(())
    }));
    // SAFETY: the call is on a reference that lives until it returns. WebView2 holds its own
    // reference to the handler until it has called it, on this thread.
    let asked = unsafe {
        environment
            .cast::<ICoreWebView2Environment13>()
            .and_then(|environment| environment.GetProcessExtendedInfos(&handler))
    };
    asked.map_err(failed(
        "ICoreWebView2Environment13::GetProcessExtendedInfos",
    ))
}

#[allow(unsafe_code)]
fn running(processes: &ICoreWebView2ProcessExtendedInfoCollection) -> Result<Vec<PageProcess>> {
    let mut count = 0;
    // SAFETY: `processes` lives until the call returns, and `count` is ours.
    unsafe { processes.Count(&raw mut count)? };
    let mut running = Vec::new();
    for index in 0..count.min(MOST) {
        // SAFETY: `processes` lives until the call returns, and has an item at `index`.
        let process = unsafe { processes.GetValueAtIndex(index) };
        // A process that ends meanwhile tells nothing, and takes nothing from the others.
        let pages = process.and_then(|process| pages_of(&process));
        running.extend(pages.into_iter().flatten());
    }
    Ok(running)
}

/// The pages `process` runs, one for each of its frames.
#[allow(unsafe_code)]
fn pages_of(process: &ICoreWebView2ProcessExtendedInfo) -> Result<Vec<PageProcess>> {
    let (mut id, mut kind) = (0, COREWEBVIEW2_PROCESS_KIND::default());
    // SAFETY: each call is on a reference that lives until it returns, and `id` and `kind` are ours.
    unsafe {
        let info = process.ProcessInfo()?;
        info.Kind(&raw mut kind)?;
        info.ProcessId(&raw mut id)?;
    }
    if kind != COREWEBVIEW2_PROCESS_KIND_RENDERER {
        return Ok(Vec::new());
    }
    // SAFETY: `process` lives until the call returns.
    let frames = unsafe { process.AssociatedFrameInfos()? };
    // SAFETY: `frames` lives until the call returns. The iterator reads the collection, which is why
    // `frames` is kept until the last read.
    let each = unsafe { frames.GetIterator()? };
    let mut pages = Vec::new();
    let mut more = BOOL(0);
    // SAFETY: `each` and `more` live until the call returns.
    unsafe { each.HasCurrent(&raw mut more)? };
    for _ in 0..MOST {
        if !more.as_bool() {
            break;
        }
        // SAFETY: `each` has a frame, as it has just said, and `more` is ours.
        let frame = unsafe { each.GetCurrent()? };
        // Nor does a frame that goes meanwhile.
        if let Ok(page) = page_of(frame) {
            pages.push(PageProcess {
                page,
                process: id.cast_unsigned(),
            });
        }
        // SAFETY: `each` and `more` live until the call returns.
        unsafe { each.MoveNext(&raw mut more)? };
    }
    drop(frames);
    Ok(pages)
}

/// The id of the main frame of the page `frame` is in.
#[allow(unsafe_code)]
fn page_of(mut frame: ICoreWebView2FrameInfo) -> Result<u32> {
    for _ in 0..MOST {
        // SAFETY: `frame` lives until the call returns. The main frame has no parent.
        let parent = unsafe { frame.cast::<ICoreWebView2FrameInfo2>()?.ParentFrameInfo() };
        match parent {
            Ok(parent) => frame = parent,
            Err(_) => break,
        }
    }
    let mut id = 0;
    // SAFETY: `frame` lives until the call returns, and `id` is ours.
    unsafe {
        frame
            .cast::<ICoreWebView2FrameInfo2>()?
            .FrameId(&raw mut id)?;
    }
    Ok(id)
}
