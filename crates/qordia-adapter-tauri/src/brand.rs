//! The windows of the desk's own pages: the splash it shows while it starts, and its About page.

use core::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use qordia_theme::ThemeStack;
use qordia_windows::DeskText;
use tauri::{AppHandle, Manager, Runtime, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::environment::{OwnPage, Profile, build_window, raise_page};
use crate::own_pages::OwnPages;
use crate::scheme_url;
use crate::theme::THEME_SCHEME;

/// The splash's window label, and its path on the theme's scheme.
pub(crate) const SPLASH: &str = "splash";
/// The About page's window label, and its path on the theme's scheme.
pub(crate) const ABOUT: &str = "about";

/// What the desk's windows of its pages need: the name its theme gives the runtime, whether the
/// splash is still wanted, as its window takes a while to build, and the pages themselves.
#[derive(Debug)]
pub(crate) struct Brand {
    product: String,
    splash_wanted: AtomicBool,
    pub(crate) pages: Arc<OwnPages>,
}

impl Brand {
    pub(crate) fn new(theme: &ThemeStack, pages: Arc<OwnPages>) -> Self {
        Self {
            product: theme.package().product().to_owned(),
            splash_wanted: AtomicBool::new(false),
            pages,
        }
    }

    /// The title of the About page's window and of the tray's item that opens it, once the
    /// runtime gives the desk's text.
    pub(crate) fn about(&self) -> Option<String> {
        self.pages.about()
    }
}

/// The address of the page `label` names on the theme's scheme.
fn page_url(label: &str) -> Option<WebviewUrl> {
    let url = scheme_url(THEME_SCHEME, &format!("/{label}")).ok()?;
    Some(WebviewUrl::CustomProtocol(url))
}

/// Opens the About page, or brings it to the front.
pub(crate) fn show_about<R: Runtime>(app: &AppHandle<R>) {
    let (Some(brand), Some(url)) = (app.try_state::<Brand>(), page_url(ABOUT)) else {
        return;
    };
    let Some(title) = brand.about() else {
        return;
    };
    let page = OwnPage {
        label: ABOUT,
        url,
        title,
        size: (400.0, 320.0),
    };
    raise_page(app, page);
}

/// Makes the About page of `app` again with `text`: an About window that is open shows it at
/// once, or closes when the desk has no About page now.
pub(crate) fn set_text<R: Runtime>(app: &AppHandle<R>, text: &DeskText) {
    let Some(brand) = app.try_state::<Brand>() else {
        return;
    };
    brand.pages.set_text(text);
    let Some(window) = app.get_webview_window(ABOUT) else {
        return;
    };
    let Some(title) = brand.about() else {
        return close(&window);
    };
    if let Err(error) = window.set_title(&title).and_then(|()| window.reload()) {
        tracing::warn!(%error, "cannot show the About page in the desk's new text");
    }
}

/// Shows the splash, or closes it. Its window is built on a worker, which may wait for the event
/// loop to start: it builds none if the splash is no longer wanted by then, and closes the one it
/// built if it is no longer wanted once built.
pub(crate) fn show_splash<R: Runtime>(app: &AppHandle<R>, shown: bool) {
    let Some(brand) = app.try_state::<Brand>() else {
        return;
    };
    // For `pnpm test:theme`, as a desk may open before its splash loads. Never in a release build.
    let kept = cfg!(debug_assertions) && std::env::var_os("QORDIA_TEST_SPLASH").is_some();
    brand.splash_wanted.store(shown || kept, Ordering::Relaxed);
    let window = app.get_webview_window(SPLASH);
    if !shown {
        if let Some(window) = window
            && !kept
        {
            close(&window);
        }
        return;
    }
    let Some(url) = page_url(SPLASH).filter(|_| window.is_none()) else {
        return;
    };
    let (app, title) = (app.clone(), brand.product.clone());
    tauri::async_runtime::spawn_blocking(move || {
        if !splash_wanted(&app) {
            return;
        }
        let builder = WebviewWindowBuilder::new(&app, SPLASH, url)
            .title(title)
            .inner_size(480.0, 300.0)
            .center()
            .decorations(false)
            .resizable(false)
            .skip_taskbar(true);
        match build_window(builder, &Profile::desk(), &app) {
            Ok(window) if !splash_wanted(&app) => close(&window),
            Ok(_) => {}
            Err(error) => tracing::warn!(%error, "cannot show the splash"),
        }
    });
}

fn splash_wanted<R: Runtime>(app: &AppHandle<R>) -> bool {
    let brand = app.try_state::<Brand>();
    brand.is_some_and(|brand| brand.splash_wanted.load(Ordering::Relaxed))
}

fn close<R: Runtime>(window: &WebviewWindow<R>) {
    if let Err(error) = window.close() {
        tracing::warn!(label = window.label(), %error, "cannot close a window");
    }
}
