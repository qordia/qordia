//! Making a window again, in place of one whose webview is of no more use.

use core::time::Duration;
use std::sync::Arc;
use std::thread;

use qordia_windows::{HostError, Kind, StoppedText, WindowSpec};
use tauri::{AppHandle, Manager, Runtime, WebviewWindow};
use url::Url;

use crate::brand::Brand;
use crate::making::build;
use crate::reports::{News, Reports};
use crate::webview::{address, page_address};
#[cfg(windows)]
use crate::{snapping, tabs};
use crate::{window_label, window_of};

/// How often to look whether a window has gone, and how many times, 5 seconds in all.
const LOOK: Duration = Duration::from_millis(10);
const LOOKS: usize = 500;

/// Makes the window of `spec.instance` again, on a worker, as `spec`: on its page, or with `stopped`
/// on the desk's own that says so. It reports the window as closed if it cannot, or if the window is
/// to close meanwhile.
pub(crate) fn rebuild<R: Runtime>(
    app: &AppHandle<R>,
    spec: WindowSpec,
    stopped: Option<&StoppedText>,
) -> Result<(), HostError> {
    let page = page_address(&spec)?;
    let page = match stopped {
        Some(text) => stopped_page(app, &spec, text, &page)?,
        None => page,
    };
    let reports = Arc::clone(&app.state::<Arc<Reports>>());
    // Before it looks for the window, which may close meanwhile: the desk hears of that from here.
    reports.rebuild(spec.instance.clone());
    let Some(old) = window_of(app, &spec.instance) else {
        reports.rebuilt(&spec.instance);
        reports.add(spec.instance.clone(), News::Closed);
        return Err(HostError::NoSuchWindow(spec.instance));
    };
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let made = replace(&app, &old, &spec, page);
        let closes = reports.rebuilt(&spec.instance);
        if let Err(error) = &made {
            tracing::warn!(instance = %spec.instance, %error, "cannot make a window again");
        }
        // It may have closed as soon as it opened.
        if closes || made.is_err() || window_of(&app, &spec.instance).is_none() {
            clear(&app, &spec).ok();
            #[cfg(windows)]
            {
                tabs::closing(&app, core::slice::from_ref(&spec.instance));
                snapping::gone(&app, &spec.instance);
            }
            reports.add(spec.instance, News::Closed);
        } else {
            // Where it is now, which may not be where the other was.
            reports.add(spec.instance.clone(), News::Changed);
            reports.add(spec.instance, News::Rebuilt);
        }
    });
    Ok(())
}

/// Puts the window of `spec` on `page` in place of `old`, as the user had that.
fn replace<R: Runtime>(
    app: &AppHandle<R>,
    old: &WebviewWindow<R>,
    spec: &WindowSpec,
    page: Url,
) -> Result<(), HostError> {
    let keyboard = app.state::<Arc<Reports>>().has_keyboard(&spec.instance);
    let minimised = match spec.kind {
        Kind::App => minimised::of(old),
        // It comes back hidden.
        Kind::Module => Ok(None),
    };
    clear(app, spec)?;
    let window = build(app, spec, page, keyboard)?;
    #[cfg(windows)]
    if spec.kind == Kind::App {
        tabs::opened(&window, &spec.instance, spec.tab);
        if keyboard {
            tabs::wants_keyboard(app, &spec.instance);
        }
    }
    let put = minimised.and_then(|placed| match placed {
        // One that is hidden with the other apps would show.
        Some(placed) if window.is_visible()? => minimised::put(&window, placed),
        _ => Ok(()),
    });
    if let Err(error) = put {
        tracing::warn!(instance = %spec.instance, %error, "a window that was minimised shows");
    }
    Ok(())
}

/// Destroys the window of `spec`, and waits until it is gone, as a label names one window.
fn clear<R: Runtime>(app: &AppHandle<R>, spec: &WindowSpec) -> Result<(), HostError> {
    let label = window_label(spec.kind, &spec.key, &spec.instance);
    let Some(window) = app.get_webview_window(&label) else {
        return Ok(());
    };
    window
        .destroy()
        .map_err(|error| HostError::Failed(error.to_string()))?;
    for _ in 0..LOOKS {
        if app.get_webview_window(&label).is_none() {
            return Ok(());
        }
        thread::sleep(LOOK);
    }
    Err(HostError::Failed("its window does not go".to_owned()))
}

/// The address of the desk's page that says in `text` that the app of `spec`, whose own is `app`,
/// stopped.
fn stopped_page<R: Runtime>(
    handle: &AppHandle<R>,
    spec: &WindowSpec,
    text: &StoppedText,
    app: &Url,
) -> Result<Url, HostError> {
    let brand = handle.try_state::<Brand>();
    let brand = brand.ok_or_else(|| HostError::Failed("the desk has no pages".to_owned()))?;
    address(&brand.pages.stopped(&spec.instance, text, app))
}

/// Minimised windows, which Windows keeps with where they go once restored.
#[cfg(windows)]
mod minimised {
    use tauri::{Runtime, WebviewWindow};
    use winsafe::{WINDOWPLACEMENT, co};

    use crate::showing::{handle, refused};

    /// How the system has `window`, if it is minimised.
    pub(super) fn of<R: Runtime>(
        window: &WebviewWindow<R>,
    ) -> tauri::Result<Option<WINDOWPLACEMENT>> {
        let Some(window) = handle(window)? else {
            return Ok(None);
        };
        let mut placed = WINDOWPLACEMENT::default();
        window.GetWindowPlacement(&mut placed).map_err(refused)?;
        Ok((placed.showCmd == co::SW::SHOWMINIMIZED).then_some(placed))
    }

    /// Has `window` be as `placed`.
    pub(super) fn put<R: Runtime>(
        window: &WebviewWindow<R>,
        mut placed: WINDOWPLACEMENT,
    ) -> tauri::Result<()> {
        let Some(hwnd) = handle(window)? else {
            return Ok(());
        };
        placed.showCmd = co::SW::SHOWMINNOACTIVE;
        hwnd.SetWindowPlacement(&placed).map_err(refused)
    }
}

/// Minimised windows. Once restored they are where the runtime places them.
#[cfg(not(windows))]
mod minimised {
    use tauri::{Runtime, WebviewWindow};

    /// That a window is minimised.
    pub(super) struct Minimised;

    /// Whether `window` is.
    pub(super) fn of<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<Option<Minimised>> {
        Ok(window.is_minimized()?.then_some(Minimised))
    }

    /// Minimises `window`.
    pub(super) fn put<R: Runtime>(window: &WebviewWindow<R>, _: Minimised) -> tauri::Result<()> {
        window.minimize()
    }
}
