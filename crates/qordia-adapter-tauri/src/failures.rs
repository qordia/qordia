//! Pages whose process ended or hangs, as the webview tells of them. The runtime decides what brings
//! back those of apps and modules; the desk's own close, and it raises the sign-in page again.

use std::sync::Arc;

use qordia_types::audit_event_v1::ApprovalAnswer;
use qordia_windows::PageFailure;
use tauri::{AppHandle, Builder, Manager, Runtime};
#[cfg(windows)]
use {qordia_sys_windows::ProcessFailure, tauri::WebviewWindow};

use crate::approval_page::approval_of;
use crate::approving::give;
use crate::reports::{News, Reports};
use crate::sign_in::SIGN_IN;
use crate::{desk, instance_of};
#[cfg(windows)]
use crate::{strip_page::is_strip, tabs};

/// Hears of each failure of the page of `window`, which was just built.
#[cfg(windows)]
pub(crate) fn watch<R: Runtime>(window: &WebviewWindow<R>) {
    let (app, label) = (window.app_handle().clone(), window.label().to_owned());
    let asked = window.with_webview(move |webview| {
        let name = label.clone();
        let heard = move |failure| failed(&app, &name, how(failure));
        if let Err(error) = qordia_sys_windows::on_process_failed(&webview.controller(), heard) {
            tracing::warn!(label, %error, "a page of this window stays down if it crashes");
        }
    });
    if let Err(error) = asked {
        tracing::debug!(label = window.label(), %error, "the window closed");
    }
}

#[cfg(windows)]
const fn how(failure: ProcessFailure) -> PageFailure {
    match failure {
        ProcessFailure::PageEnded => PageFailure::Ended,
        ProcessFailure::PageHung => PageFailure::Hung,
        ProcessFailure::BrowserEnded => PageFailure::BrowserEnded,
    }
}

/// Has the app `builder` makes hear of pages whose process ended, where the system tells Tauri of
/// them. On Windows each window is watched as it is built.
#[must_use]
pub fn watch_pages<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    #[cfg(target_os = "macos")]
    let builder = builder.on_web_content_process_terminate(|webview| {
        failed(webview.app_handle(), webview.label(), PageFailure::Ended);
    });
    builder
}

/// The page of the window labelled `label` failed as `how` says. Called on the event loop, which
/// may be in the middle of the webview's own event.
#[cfg_attr(
    not(any(windows, target_os = "macos")),
    expect(dead_code, reason = "Tauri hears of no page's end there")
)]
fn failed<R: Runtime>(app: &AppHandle<R>, label: &str, how: PageFailure) {
    if let Some(instance) = instance_of(label) {
        #[cfg(windows)]
        if how == PageFailure::BrowserEnded {
            tabs::ended(app, &instance);
        }
        let reports = app.state::<Arc<Reports>>();
        reports.add(instance, News::PageFailed(how));
        return;
    }
    tracing::warn!(label, ?how, "a page of the desk's own failed");
    #[cfg(windows)]
    if is_strip(label) {
        tabs::failed(app, label, how);
        return;
    }
    let (app, label) = (app.clone(), label.to_owned());
    tauri::async_runtime::spawn_blocking(move || {
        // Before its window closes, which would say that the user closed it.
        if let Some(id) = approval_of(&label) {
            give(&app, &id, ApprovalAnswer::Failed);
        }
        if let Some(window) = app.get_webview_window(&label) {
            window.destroy().ok();
        }
        if label == SIGN_IN
            && let Some(desk) = desk(&app)
        {
            desk.sign_in_page_failed();
        }
    });
}
