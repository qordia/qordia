//! The processes WebView2 runs pages in: when one a webview needs ends or hangs.

use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PROCESS_FAILED_KIND, COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE, ICoreWebView2Controller,
};
use webview2_com::ProcessFailedEventHandler;

use crate::error::{SysError, failed};

/// What happened to a process a webview needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProcessFailure {
    /// The one that ran its page ended. The webview can load a page again.
    PageEnded,
    /// The one that runs its page does not answer the user.
    PageHung,
    /// The browser process ended, so the webview is of no more use.
    BrowserEnded,
}

/// Tells `heard`, on the thread that made `webview`, each time a process it needs fails. WebView2
/// starts the others it runs, such as the GPU's, again by itself, and a frame whose process ended
/// leaves the page around it be, so those are not told.
///
/// # Errors
///
/// [`SysError`] when WebView2 refuses, as on a thread other than the one that made the webview.
#[allow(unsafe_code)]
pub fn on_process_failed(
    webview: &ICoreWebView2Controller,
    heard: impl Fn(ProcessFailure) + 'static,
) -> Result<(), SysError> {
    let handler = ProcessFailedEventHandler::create(Box::new(move |_, failure| {
        let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
        if let Some(failure) = failure {
            // SAFETY: `failure` lives until the handler returns, and `kind` is ours.
            unsafe { failure.ProcessFailedKind(&raw mut kind)? };
            if let Some(failure) = told(kind) {
                heard(failure);
            }
        }
        Ok(())
    }));
    let mut token = 0;
    // SAFETY: each call is on a reference that lives until it returns, and `token` is ours. WebView2
    // holds its own reference to the handler until the webview goes, and calls it on this thread.
    let added = unsafe {
        webview
            .CoreWebView2()
            .and_then(|webview| webview.add_ProcessFailed(&handler, &raw mut token))
    };
    added.map_err(failed("ICoreWebView2::add_ProcessFailed"))
}

const fn told(kind: COREWEBVIEW2_PROCESS_FAILED_KIND) -> Option<ProcessFailure> {
    match kind {
        COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => {
            Some(ProcessFailure::BrowserEnded)
        }
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => Some(ProcessFailure::PageEnded),
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE => {
            Some(ProcessFailure::PageHung)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_PROCESS_FAILED_KIND_FRAME_RENDER_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED,
    };

    #[test]
    fn only_what_stops_a_page_is_told() {
        let ended = COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED;
        assert_eq!(told(ended), Some(ProcessFailure::PageEnded));
        for kind in [
            COREWEBVIEW2_PROCESS_FAILED_KIND_FRAME_RENDER_PROCESS_EXITED,
            COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED,
        ] {
            assert_eq!(told(kind), None);
        }
    }
}
