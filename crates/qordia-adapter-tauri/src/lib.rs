//! The Tauri adapter: opens app and module windows (`WindowHost`), carries the desktop agent's
//! messages and window events to their pages (`Transport` and `EventSink`), puts each app's and
//! module's IPC access in force as a Tauri capability, serves static app bundles and module
//! pages, carries the `qordia` IPC plugin, and provides the desktop around a desk (tray, icon,
//! link prompt).
//!
//! Adapter crate: it translates decisions made in the domain crates and holds no business
//! rules. Generic over the Tauri runtime, so tests drive the same code on the mock runtime.
#![forbid(unsafe_code)]

mod about_page;
mod appearance;
mod approval_page;
mod approving;
mod brand;
mod bundle;
mod calls;
mod capability;
mod channel_icon;
mod desk;
mod dialogs;
mod edges;
mod environment;
mod failures;
mod frame;
mod host;
mod hotkeys;
mod loading;
mod locale;
mod making;
#[cfg(windows)]
mod menus;
mod notifier;
mod own_pages;
mod pages;
mod placing;
mod plugin;
mod protect;
mod remaking;
mod reports;
mod screen;
mod seen;
mod showing;
mod sign_in;
#[cfg(windows)]
mod snapping;
#[cfg(windows)]
mod steady;
mod strip_page;
mod system;
#[cfg(windows)]
mod system_menu;
#[cfg(windows)]
mod tabs;
mod theme;
mod titles;
mod tray;
mod usage;
mod webview;

use std::path::PathBuf;
use std::sync::Arc;

use qordia_core::{AppId, AppKey, InstanceId};
use qordia_windows::Kind;
use tauri::{AppHandle, Manager, Runtime, WebviewWindow};

pub use appearance::SystemLookReader;
pub use approving::ApprovalWindows;
pub use bundle::{serve_bundles, serve_modules};
pub use capability::grant;
#[cfg(windows)]
pub use desk::while_responsive;
pub use desk::{desk_ends, icon, keep_running_in_tray, with_desk};
pub use dialogs::{confirm_link, report_failure, tell, tell_once};
pub use environment::{check_webview2_here, webview_crash_reports, webview_version};
pub use failures::watch_pages;
pub use host::TauriWindowHost;
pub use hotkeys::hotkeys;
pub use locale::system_locale;
pub use notifier::{LoggedNotifier, OsNotifier};
pub use pages::{Pages, manage_pages};
pub use plugin::plugin;
pub use sign_in::SIGN_IN;
pub use system::{OsPresence, OsRandom};
pub use theme::serve_theme;
pub use tray::tray;
pub use usage::app_processes;

/// What the labels, schemes and capabilities of windows of `kind` start with. An app and a module
/// with the same key never share one.
const fn prefix(kind: Kind) -> &'static str {
    match kind {
        Kind::App => "app",
        Kind::Module => "module",
    }
}

/// The window label of an app's or a module's instance: `app:<key>:<instance>` or
/// `module:<key>:<instance>`. Keys never contain `:`, so the label names exactly one of them.
#[must_use]
pub fn window_label(kind: Kind, key: &AppKey, instance: &InstanceId) -> String {
    format!("{}:{key}:{instance}", prefix(kind))
}

/// The label pattern of every window of the app or module with `key`, for its capability.
fn window_pattern(kind: Kind, key: &AppKey) -> String {
    format!("{}:{key}:*", prefix(kind))
}

/// The instance a window's label names, with whose it is, or `None` for the runtime's own
/// windows.
fn page_of(label: &str) -> Option<(Kind, InstanceId)> {
    let (start, rest) = label.split_once(':')?;
    let kind = [Kind::App, Kind::Module]
        .into_iter()
        .find(|k| prefix(*k) == start)?;
    let (_key, instance) = rest.split_once(':')?;
    Some((kind, InstanceId::parse(instance).ok()?))
}

/// The instance an app's or a module's window label names.
fn instance_of(label: &str) -> Option<InstanceId> {
    page_of(label).map(|(_, instance)| instance)
}

/// The window of an app's or a module's instance, which has its page. What is about the window on the
/// screen asks [`seen::seen`] for it.
fn window_of<R: Runtime>(app: &AppHandle<R>, instance: &InstanceId) -> Option<WebviewWindow<R>> {
    let desk = desk(app)?;
    let (kind, key) = desk.window_key(instance).ok()?;
    app.get_webview_window(&window_label(kind, key, instance))
}

/// The runtime the app manages, once start-up has put it there.
fn desk<R: Runtime>(app: &AppHandle<R>) -> Option<Arc<qordia_runtime::Runtime>> {
    app.try_state::<Arc<qordia_runtime::Runtime>>()
        .map(|state| Arc::clone(&state))
}

/// The URI scheme that serves the bundle of the app, or the pages of the module, with `key`. It
/// names their capability too.
fn bundle_scheme(kind: Kind, key: &AppKey) -> String {
    format!("{}-{key}", prefix(kind))
}

/// The origin of the runtime's scheme `scheme`. Tauri serves a custom scheme as
/// `http://<scheme>.localhost` on Windows and Android, and as `<scheme>://localhost` elsewhere.
fn scheme_origin(scheme: &str) -> String {
    if cfg!(any(windows, target_os = "android")) {
        format!("http://{scheme}.localhost")
    } else {
        format!("{scheme}://localhost")
    }
}

/// The address of `path`, which starts with `/`, on the runtime's scheme `scheme`, as a webview
/// opens it: Tauri maps it to the scheme's origin.
fn scheme_url(scheme: &str, path: &str) -> Result<url::Url, url::ParseError> {
    url::Url::parse(&format!("{scheme}://localhost{path}"))
}

/// Why the adapter could not set an app up.
#[derive(Debug, thiserror::Error)]
pub enum AdapterError {
    /// An app's bundle folder, or a module's folder, is missing or unreadable.
    #[error("the folder of `{app}` ({}) cannot be used: {source}", path.display())]
    BundleFolder {
        /// The app or module.
        app: AppId,
        /// The folder.
        path: PathBuf,
        /// Why.
        source: std::io::Error,
    },
    /// Tauri refused a capability.
    #[error("cannot grant IPC access to `{key}`: {reason}")]
    Grant {
        /// The capability.
        key: String,
        /// Tauri's reason.
        reason: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brand::{ABOUT, SPLASH};
    use qordia_core::fakes::SequentialIdGen;

    #[test]
    fn labels_name_one_instance_of_one_app_or_module() {
        let key = AppKey::of(&AppId::parse("chart").unwrap()).unwrap();
        let instance = InstanceId::generate(&SequentialIdGen::new());
        let label = window_label(Kind::App, &key, &instance);
        assert_eq!(label, "app:chart:00000000-0000-0000-0000-000000000001");
        assert_eq!(page_of(&label), Some((Kind::App, instance.clone())));
        assert_eq!(window_pattern(Kind::App, &key), "app:chart:*");
        assert_eq!(bundle_scheme(Kind::App, &key), "app-chart");
        let label = window_label(Kind::Module, &key, &instance);
        assert_eq!(label, "module:chart:00000000-0000-0000-0000-000000000001");
        assert_eq!(page_of(&label), Some((Kind::Module, instance)));
        assert_eq!(window_pattern(Kind::Module, &key), "module:chart:*");
        assert_eq!(bundle_scheme(Kind::Module, &key), "module-chart");
        for other in [SIGN_IN, SPLASH, ABOUT, "app:chart", "app:chart:", "main"] {
            assert_eq!(page_of(other), None, "{other}");
        }
    }
}
