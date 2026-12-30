//! What happens as the pages of apps and modules load.

use qordia_core::InstanceId;
use tauri::webview::{PageLoadEvent, PageLoadPayload};
use tauri::{AppHandle, Runtime};
use url::Url;

use crate::own_pages::says_stopped;
use crate::{desk, pages};
#[cfg(windows)]
use crate::{steady, tabs};

/// The page in the window of `instance` loads as `page` says.
pub(crate) fn loads<R: Runtime>(
    app: &AppHandle<R>,
    instance: &InstanceId,
    page: &PageLoadPayload<'_>,
) {
    match page.event() {
        PageLoadEvent::Started => starts(app, instance, page.url()),
        #[cfg(windows)]
        // Not the blank page that some windows start on.
        PageLoadEvent::Finished if page.url().scheme() != "about" => tabs::loaded(app, instance),
        PageLoadEvent::Finished => {}
    }
}

/// The page at `url` starts to load in the window of `instance`, in place of the one before, which
/// is gone before this one can call. The runtime's own close path covers closes.
fn starts<R: Runtime>(app: &AppHandle<R>, instance: &InstanceId, url: &Url) {
    // The runtime first, so it sends nothing more to the page once it is gone.
    if let Some(desk) = desk(app) {
        desk.page_left(instance);
        if !says_stopped(url) {
            desk.page_starts(instance);
        }
    }
    pages::gone(app, instance);
    // The parts of the window that show are those the page before asked for.
    #[cfg(windows)]
    steady::uncut(app, instance);
}
