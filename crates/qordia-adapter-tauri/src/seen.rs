//! Which windows the user sees the pages of apps and modules in. Whatever is about a window on the
//! screen, such as its place or its title, asks here, and whatever is about its page asks
//! [`window_of`].

use qordia_core::InstanceId;
use qordia_windows::Kind;
use tauri::{AppHandle, Manager, Runtime, WebviewWindow};

use crate::{page_of, window_of};
#[cfg(windows)]
use crate::{strip_page::is_strip, tabs};

/// The window that the user sees the page of `instance` in: its own, or the frame that it shares.
pub(crate) fn seen<R: Runtime>(
    app: &AppHandle<R>,
    instance: &InstanceId,
) -> Option<WebviewWindow<R>> {
    #[cfg(windows)]
    if let Some(frame) = tabs::frame_of(app, instance) {
        return Some(frame);
    }
    window_of(app, instance)
}

/// The windows that the user sees the pages of apps in, each with its instance: of a frame, the one that
/// the groups know it by.
pub(crate) fn all_seen<R: Runtime>(
    app: &AppHandle<R>,
) -> impl Iterator<Item = (InstanceId, WebviewWindow<R>)> {
    let windows = app.webview_windows().into_iter();
    windows.filter_map(|(label, window)| Some((known_as(app, &label)?, window)))
}

#[cfg(windows)]
use tabs::known_as;

/// The app instance whose page the window labelled `label` has. No windows share a frame here.
#[cfg(not(windows))]
fn known_as<R: Runtime>(_: &AppHandle<R>, label: &str) -> Option<InstanceId> {
    app_of(label)
}

/// Whether the window labelled `label` is made to show the pages of apps: that of one, or a frame.
#[cfg(windows)]
pub(crate) fn shows_apps(label: &str) -> bool {
    app_of(label).is_some() || is_strip(label)
}

/// The app instance that the window labelled `label` belongs to, if it is an app's.
pub(crate) fn app_of(label: &str) -> Option<InstanceId> {
    match page_of(label)? {
        (Kind::App, instance) => Some(instance),
        (Kind::Module, _) => None,
    }
}
