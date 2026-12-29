//! Which windows the user sees the pages of apps and modules in. Whatever is about a window on the
//! screen, such as its place or its title, asks here, and whatever is about its page asks
//! [`window_of`].

use qordia_core::InstanceId;
use qordia_windows::Kind;
use tauri::{AppHandle, Manager, Runtime, WebviewWindow};

use crate::{page_of, window_of};

/// The window that the user sees the page of `instance` in.
pub(crate) fn seen<R: Runtime>(
    app: &AppHandle<R>,
    instance: &InstanceId,
) -> Option<WebviewWindow<R>> {
    window_of(app, instance)
}

/// The windows that the user sees the pages of apps in, each with the instance it stands for.
pub(crate) fn all_seen<R: Runtime>(
    app: &AppHandle<R>,
) -> impl Iterator<Item = (InstanceId, WebviewWindow<R>)> {
    let windows = app.webview_windows().into_iter();
    windows.filter_map(|(label, window)| match page_of(&label)? {
        (Kind::App, instance) => Some((instance, window)),
        (Kind::Module, _) => None,
    })
}
