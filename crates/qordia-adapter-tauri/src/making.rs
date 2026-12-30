//! Making the windows of apps and modules.

use std::sync::Arc;

use qordia_windows::{HostError, Keyboard, Kind, Position, Size, Spot, WindowSpec};
use tauri::{AppHandle, Manager, Runtime, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use url::Url;

use crate::environment::{Profile, build_window};
use crate::frame;
use crate::loading::loads;
use crate::protect;
use crate::reports::{News, Reports};
use crate::screen::put;
use crate::showing::{Hidden, maximise_quietly, opened};
use crate::strip_page;
#[cfg(windows)]
use crate::tabs;
use crate::titles;
use crate::webview::{address, may_visit, origin, preload};
use crate::window_label;

/// The script that goes to another tab on the keys that an app's page has no use for, bundled from
/// `@qordia/strip` by `cargo xtask codegen`.
const TAB_KEYS: &str = include_str!("generated/keys.js");

/// Whether the window of `spec` is built see-through, for the system to draw a backdrop behind its page.
fn is_clear(spec: &WindowSpec) -> bool {
    spec.translucent && crate::appearance::draws_backdrops()
}

/// The window of `spec`, which opens on `start` and may go to `page`, with the keyboard if `keyboard`
/// says so.
fn describe<'a, R: Runtime>(
    app: &'a AppHandle<R>,
    spec: &WindowSpec,
    (start, page): (Url, Url),
    keyboard: bool,
) -> WebviewWindowBuilder<'a, R, AppHandle<R>> {
    let label = window_label(spec.kind, &spec.key, &spec.instance);
    let (kind, home, first) = (spec.kind, origin(spec), [start.clone(), page]);
    let instance = spec.instance.clone();
    let axes = |size: Size| (f64::from(size.width()), f64::from(size.height()));
    let ((width, height), (min_width, min_height)) = (axes(spec.size), axes(Size::min(spec.kind)));
    // A tab has its size below the strip of the frame, which takes the place of its window.
    let above = if spec.tab { strip_page::HEIGHT } else { 0 };
    let mut builder = WebviewWindowBuilder::new(app, label, WebviewUrl::External(start))
        .initialization_script(preload(spec))
        .title(&spec.title)
        .inner_size(width, height + f64::from(above))
        .min_inner_size(min_width, min_height)
        .resizable(spec.resizable)
        .decorations(spec.style.frame)
        .transparent(is_clear(spec))
        .always_on_top(spec.style.always_on_top)
        .skip_taskbar(!spec.style.taskbar)
        .focusable(spec.keyboard != Keyboard::Never)
        // Elsewhere Tauri zooms with a script, which a desk's pages may not run.
        .zoom_hotkeys_enabled(cfg!(windows) && spec.style.frame)
        .on_navigation(move |url| first.contains(url) || may_visit(kind, &home, url))
        .on_page_load(move |window, page| loads(window.app_handle(), &instance, &page));
    builder = protect::protected(builder, spec);
    if cfg!(windows) && kind == Kind::App {
        builder = builder.initialization_script_for_all_frames(TAB_KEYS);
    }
    if kind == Kind::Module {
        // With a shadow, Windows puts an invisible frame around a frameless window, and its
        // content would not be where its module puts it.
        builder = builder.visible(false).shadow(false);
    }
    // One that is made again stays hidden.
    if spec.tab || app.state::<Hidden>().is_by_app(&spec.instance) {
        builder = builder.visible(false);
    }
    if spec.page_title {
        builder = titles::followed(builder, spec);
    }
    match spec.spot {
        Some(Spot::Position(Position { x, y })) => builder = builder.position(x.into(), y.into()),
        // The builder takes no physical pixels, so it moves there before anyone sees it. One that
        // must leave the keyboard moves in sight, as a hidden one would take it once it shows.
        Some(Spot::Corner(_)) if keyboard => builder = builder.visible(false),
        _ => {}
    }
    builder.focused(keyboard)
}

/// Builds the window of `spec`, on a worker, and opens `page` in it. The runtime hears how that went.
pub(crate) fn make<R: Runtime>(app: &AppHandle<R>, spec: WindowSpec, page: Url) {
    let built = build(app, &spec, page, spec.keyboard == Keyboard::AtOnce);
    #[cfg(windows)]
    match &built {
        Ok(window) if spec.kind == Kind::App => tabs::opened(window, &spec.instance, false),
        Ok(_) => {}
        Err(_) => tabs::closing(app, core::slice::from_ref(&spec.instance)),
    }
    let label = window_label(spec.kind, &spec.key, &spec.instance);
    let reports = app.state::<Arc<Reports>>();
    let Err(reason) = built else {
        reports.add(spec.instance, News::Opened);
        return;
    };
    // Before the window reports that it closed, which does not say why.
    reports.add(spec.instance, News::OpenFailed(reason));
    if let Some(window) = app.get_webview_window(&label) {
        window.destroy().ok();
    }
}

/// Builds the window of `spec`, and opens `page` in it: with the keyboard if `keyboard` says so,
/// unless it is a module's or hidden, as one that is to be a tab. One that fails may leave the window there.
pub(crate) fn build<R: Runtime>(
    app: &AppHandle<R>,
    spec: &WindowSpec,
    page: Url,
    keyboard: bool,
) -> Result<WebviewWindow<R>, HostError> {
    // WebView2 takes away its own controls only from a window's next page on, and a page that starts
    // at once may draw in the desk's scheme before it gets the system's.
    let blank_first =
        cfg!(windows) && (protect::limits_browser(spec.protection) || spec.theme.is_none());
    let start = if blank_first {
        address("about:blank")?
    } else {
        page.clone()
    };
    // The webview of a module would take the keyboard as it is made, though hidden: the window gets
    // it when its module asks.
    let keyboard = keyboard && spec.kind == Kind::App && !spec.tab;
    let failed = |error: tauri::Error| HostError::Failed(error.to_string());
    #[cfg(windows)]
    if spec.kind == Kind::App {
        tabs::opens(app, spec);
    }
    if is_clear(spec) {
        let label = window_label(spec.kind, &spec.key, &spec.instance);
        frame::see_through(app, label).map_err(failed)?;
    }
    let builder = describe(app, spec, (start, page.clone()), keyboard);
    let window = build_window(builder, &Profile::of(spec), app).map_err(HostError::Failed)?;
    #[cfg(windows)]
    {
        protect::finish(&window, spec.protection).map_err(HostError::Failed)?;
        if spec.theme.is_none() {
            frame::follow_system(&window);
        }
    }
    if blank_first {
        window.navigate(page).map_err(failed)?;
    }
    if let Some(spot @ Spot::Corner(_)) = spec.spot {
        put(&window, spot).map_err(failed)?;
    }
    if spec.maximised {
        let maximised = if keyboard {
            window.maximize()
        } else {
            maximise_quietly(&window)
        };
        maximised.map_err(failed)?;
    }
    match spec.kind {
        Kind::App if spec.tab => {}
        Kind::App => opened(&window).map_err(failed)?,
        Kind::Module => frame::module_ready(&window),
    }
    Ok(window)
}
