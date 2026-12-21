//! Where every window of the desk is built, each in its profile, so that no app reads what another
//! keeps. On Windows, its webview is made in a WebView2 environment the adapter makes, not wry, so
//! that WebView2 keeps its crash dumps here, for the runtime, rather than sending them to Microsoft.
//! Clippy refuses `WebviewWindowBuilder::build` anywhere else.

use std::path::PathBuf;

use qordia_policy::{WEBVIEW2_MINIMUM, WebView2Refusal, check_webview2};
use qordia_windows::WindowSpec;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager, Runtime, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
#[cfg(windows)]
use {
    qordia_sys_windows::WebViewEnvironment,
    std::sync::mpsc::{SyncSender, sync_channel},
};

use crate::prefix;

/// Whether pages may sign in with the account the user is logged on to Windows with. Every webview
/// of the desk shares a browser process, which takes one answer for all.
#[cfg_attr(not(windows), expect(dead_code, reason = "only WebView2 can"))]
pub(crate) struct SingleSignOn(pub(crate) bool);

/// Where the pages of a window keep their cookies, their storage and the rest, apart from the
/// windows of every other profile.
pub(crate) struct Profile {
    id: [u8; 16],
    /// Whether none of it goes to disk, or outlasts the last window of the profile.
    private: bool,
}

impl Profile {
    /// The profile of `spec`'s window: its session's, or its app's or module's own.
    pub(crate) fn of(spec: &WindowSpec) -> Self {
        let id = match &spec.storage.session {
            Some(session) => profile_id("session", session),
            None => profile_id(prefix(spec.kind), spec.key.as_str()),
        };
        Self {
            id,
            private: spec.storage.private,
        }
    }

    /// The profile of the desk's own pages, which have nothing to keep.
    pub(crate) fn desk() -> Self {
        Self {
            id: profile_id("desk", ""),
            private: true,
        }
    }
}

/// The id of the profile of the `kind` called `name`: the same each time, and no other's. No kind
/// has a `:`, so a session with an app's name has a profile of its own.
fn profile_id(kind: &str, name: &str) -> [u8; 16] {
    let digest = Sha256::digest(format!("{kind}:{name}"));
    core::array::from_fn(|i| digest.get(i).copied().unwrap_or_default())
}

/// A window of one of the desk's own pages.
pub(crate) struct OwnPage {
    /// Its label.
    pub(crate) label: &'static str,
    /// What it shows.
    pub(crate) url: WebviewUrl,
    /// Its title.
    pub(crate) title: String,
    /// The size of its content.
    pub(crate) size: (f64, f64),
}

/// Brings the window of `page` to the front, or opens it. Safe in event handlers: a new window is
/// built on a worker, because building one inside a handler deadlocks on Windows.
pub(crate) fn raise_page<R: Runtime>(app: &AppHandle<R>, page: OwnPage) {
    if let Some(window) = app.get_webview_window(page.label) {
        let shown = window
            .unminimize()
            .and_then(|()| window.show())
            .and_then(|()| window.set_focus());
        if let Err(error) = shown {
            tracing::warn!(label = page.label, %error, "cannot show a page of the desk");
        }
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (width, height) = page.size;
        let builder = WebviewWindowBuilder::new(&app, page.label, page.url)
            .title(page.title)
            .inner_size(width, height)
            .zoom_hotkeys_enabled(cfg!(windows));
        if let Err(error) = build_window(builder, &Profile::desk(), &app) {
            tracing::warn!(label = page.label, %error, "cannot open a page of the desk");
        }
    });
}

/// Waits for what the work that `ask` gives the main thread sends.
#[cfg(windows)]
pub(crate) fn answered<T>(
    ask: impl FnOnce(SyncSender<T>) -> tauri::Result<()>,
) -> Result<T, String> {
    let (answer, answered) = sync_channel(1);
    ask(answer).map_err(|e| e.to_string())?;
    answered
        .recv()
        .map_err(|_| "the desk is closing".to_owned())
}

/// Builds the window `builder` describes, with its pages in `profile`, in an environment of its own.
/// As wry would, it makes a new one for each window, on the main thread, which it waits for: it
/// shares the browser process of the others while that runs, and otherwise starts one.
#[cfg(windows)]
pub(crate) fn build_window<R: Runtime, M: Manager<R>>(
    builder: WebviewWindowBuilder<'_, R, M>,
    profile: &Profile,
    app: &AppHandle<R>,
) -> Result<WebviewWindow<R>, String> {
    let folder = webview_data(app).map_err(|e| e.to_string())?;
    let single_sign_on = app.state::<SingleSignOn>().0;
    let environment = answered(|made| {
        app.run_on_main_thread(move || {
            made.send(WebViewEnvironment::new(&folder, single_sign_on))
                .ok();
        })
    })?;
    let environment = environment.map_err(|error| {
        format!(
            "WebView2, which shows the desk's apps, did not start ({error}). Is it installed and up \
             to date?"
        )
    })?;
    #[expect(clippy::disallowed_methods, reason = "the one place windows are built")]
    let built = in_profile(builder, profile)
        .with_environment(environment.com())
        .build();
    // Released on the main thread, where it was made: had Tauri refused the window, it dropped its
    // reference here, which was not the last. If the desk is closing, it stays alive.
    app.run_on_main_thread(move || drop(environment)).ok();
    let window = built.map_err(|e| e.to_string())?;
    crate::failures::watch(&window);
    Ok(window)
}

/// Builds the window `builder` describes, with its pages in `profile`.
#[cfg(not(windows))]
pub(crate) fn build_window<R: Runtime, M: Manager<R>>(
    builder: WebviewWindowBuilder<'_, R, M>,
    profile: &Profile,
    _: &AppHandle<R>,
) -> Result<WebviewWindow<R>, String> {
    #[expect(clippy::disallowed_methods, reason = "the one place windows are built")]
    let built = in_profile(builder, profile).build();
    built.map_err(|e| e.to_string())
}

/// `builder`, with its pages in `profile`.
fn in_profile<'a, R: Runtime, M: Manager<R>>(
    builder: WebviewWindowBuilder<'a, R, M>,
    profile: &Profile,
) -> WebviewWindowBuilder<'a, R, M> {
    builder
        .profile_identifier(profile.id)
        .incognito(profile.private)
}

/// Where WebView2 keeps the crash dumps of the desk's webviews: under the folder of their data, as
/// its documentation says. `None` where the webview is not WebView2, or the folder is unknown.
#[must_use]
pub fn webview_crash_reports<R: Runtime>(app: &AppHandle<R>) -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let folder = webview_data(app).ok()?;
    Some(folder.join("EBWebView").join("Crashpad").join("reports"))
}

/// The version of the engine that shows the desk's windows, as it names itself: WebView2's on
/// Windows, the system's own on macOS. `None`, logged, when it cannot be read, as when WebView2 is
/// missing.
#[must_use]
pub fn webview_version() -> Option<String> {
    tauri::webview_version()
        .inspect_err(|error| tracing::warn!(%error, "cannot read the webview's version"))
        .ok()
}

/// Checks that WebView2 can show the desk's windows, on Windows, unless the desk is `headless` and
/// shows none: that it is there, and [`WEBVIEW2_MINIMUM`] or later. In a debug build,
/// `QORDIA_TEST_WEBVIEW2_MINIMUM` may name a later minimum, so that a test sees the refusal.
///
/// # Errors
///
/// [`WebView2Refusal`] when none is found, or it is older.
pub fn check_webview2_here(headless: bool) -> Result<(), WebView2Refusal> {
    if headless || !cfg!(windows) {
        return Ok(());
    }
    let test = cfg!(debug_assertions)
        .then(|| std::env::var("QORDIA_TEST_WEBVIEW2_MINIMUM").ok())
        .flatten();
    let minimum = test.as_deref().unwrap_or(WEBVIEW2_MINIMUM);
    check_webview2(webview_version().as_deref(), minimum)
}

/// Where Tauri keeps the webviews' data, which it would give wry.
fn webview_data<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<PathBuf> {
    app.path().app_local_data_dir()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use qordia_core::hex;

    use super::*;

    #[test]
    fn each_app_module_and_session_has_a_profile_of_its_own() {
        let ids = [
            profile_id("app", "chart"),
            profile_id("app", "blotter"),
            profile_id("module", "chart"),
            profile_id("session", "chart"),
            Profile::desk().id,
        ];
        assert_eq!(BTreeSet::from(ids).len(), ids.len());
        // Another id would lose users what their apps have stored.
        assert_eq!(hex(&ids[0]), "55ec380360952f7546b30443b06fb42f");
    }
}
