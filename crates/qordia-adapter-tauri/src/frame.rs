//! The desk's frame on every window: its scheme as the app's theme, which the event loop gives
//! every window and each webview takes from its window; its colours on each title bar and
//! border, where the system lets the desk choose them; and its backdrop behind module windows,
//! whose webviews are clear only while it shows. All are drawn on the event loop, so whoever sets
//! the frame never waits for it.

use std::collections::BTreeMap;
use std::sync::Mutex;

use qordia_core::{InstanceId, lock};
use qordia_types::theme_v1::Backdrop;
use qordia_windows::{Frame, FrameColors, Kind, Scheme, WindowLook};
use tauri::window::Color;
use tauri::{AppHandle, Manager, Runtime, Theme, Webview, WebviewWindow, Window};

use crate::{channel_icon, channel_menu};

/// The frame the desk's windows draw, and how each app window looks, by label.
#[derive(Default)]
pub(crate) struct DeskFrame(Mutex<(Frame, BTreeMap<String, WindowLook>)>);

impl DeskFrame {
    /// The frame that the window labelled `label` draws: in the colours for agents if one changed it,
    /// where the theme gives those, and with its own border, but the system's where the frame has no
    /// colours.
    fn of(&self, label: &str) -> Frame {
        let (frame, looks) = &*lock(&self.0);
        let look = looks.get(label);
        let by_agent = look.is_some_and(|look| look.by_agent);
        let agents = frame.agent_colors.filter(|_| by_agent);
        let colors = agents.or(frame.colors).map(|colors| FrameColors {
            border: look.and_then(|look| look.border).unwrap_or(colors.border),
            ..colors
        });
        Frame { colors, ..*frame }
    }

    /// How the window labelled `label` was last asked to look, if it was.
    fn look(&self, label: &str) -> Option<WindowLook> {
        lock(&self.0).1.get(label).cloned()
    }

    /// Has the window labelled `label` look as `look` says, and answers how it did. The lock ends
    /// here, as the event loop may draw the window at once.
    fn set_look(&self, label: &str, look: WindowLook) -> Option<WindowLook> {
        lock(&self.0).1.insert(label.to_owned(), look)
    }
}

/// Draws every window of `app`, and every window it builds from now on, as `frame`.
pub(crate) fn set_frame<R: Runtime>(app: &AppHandle<R>, frame: Frame) {
    let desk = app.state::<DeskFrame>();
    if core::mem::replace(&mut lock(&desk.0).0, frame) == frame {
        return;
    }
    let handle = app.clone();
    let drawn = app.run_on_main_thread(move || {
        // As it is now: a later call may have changed it since.
        let desk = handle.state::<DeskFrame>();
        let frame = lock(&desk.0).0;
        handle.set_theme(match frame.scheme {
            Scheme::System => None,
            Scheme::Light => Some(Theme::Light),
            Scheme::Dark => Some(Theme::Dark),
        });
        for window in handle.webview_windows().values() {
            let webview: &Webview<R> = window.as_ref();
            draw(&webview.window(), desk.of(window.label()));
            if is_module(window.label()) {
                clear(webview, frame.backdrop);
            }
        }
    });
    if let Err(error) = drawn {
        tracing::warn!(%error, "cannot draw the windows' frames");
    }
}

/// Draws `window`, which the event loop has just built, as the desk's frame is.
pub(crate) fn window_ready<R: Runtime>(window: &Window<R>) {
    let frame = window.state::<DeskFrame>().of(window.label());
    draw(window, frame);
}

/// Draws `window`, of the app window `instance`, as `look` says: its title, icon and frame, and its menu
/// of channels in its system menu.
pub(crate) fn dress<R: Runtime>(
    window: &WebviewWindow<R>,
    instance: &InstanceId,
    look: WindowLook,
) -> tauri::Result<()> {
    let had = window
        .state::<DeskFrame>()
        .set_look(window.label(), look)
        .and_then(|had| had.icon);
    let webview: &Webview<R> = window.as_ref();
    let (window, instance) = (webview.window(), instance.clone());
    window.app_handle().clone().run_on_main_thread(move || {
        // As it is now: a later call, which the event loop does at once if it makes it, may have
        // changed it since.
        let Some(look) = window.state::<DeskFrame>().look(window.label()) else {
            return;
        };
        if let Err(error) = window.set_title(&look.title) {
            tracing::warn!(%instance, %error, "a window keeps its title");
        }
        window_ready(&window);
        if had.is_some() || look.icon.is_some() {
            channel_icon::show(&window, look.icon);
        }
        if let Some(menu) = &look.menu {
            channel_menu::show(&window, &instance, menu);
        }
    })
}

/// Draws the icon of the window labelled `label` again, if it has one of its own, as the window is now
/// on a monitor of another scale. On the event loop only.
pub(crate) fn rescaled<R: Runtime>(app: &AppHandle<R>, label: &str) {
    let icon = app.state::<DeskFrame>().look(label);
    if let Some(icon) = icon.and_then(|look| look.icon)
        && let Some(window) = app.get_webview_window(label)
    {
        let webview: &Webview<R> = window.as_ref();
        channel_icon::show(&webview.window(), Some(icon));
    }
}

/// The window labelled `label` is gone.
pub(crate) fn gone<R: Runtime>(app: &AppHandle<R>, label: &str) {
    lock(&app.state::<DeskFrame>().0).1.remove(label);
}

/// Clears the webview of `window`, a module's that the host has just built, as the desk's frame
/// asks.
pub(crate) fn module_ready<R: Runtime>(window: &WebviewWindow<R>) {
    let backdrop = lock(&window.state::<DeskFrame>().0).0.backdrop;
    clear(window.as_ref(), backdrop);
}

/// Keeps the pages of `window` in the system's scheme, whatever the desk's: those of an app that
/// takes none of its theme. Tauri gives a webview its window's scheme as it is built, and again
/// after each [`tauri::WindowEvent::ThemeChanged`].
#[cfg(windows)]
pub(crate) fn follow_system<R: Runtime>(window: &WebviewWindow<R>) {
    let changed = window.clone();
    window.on_window_event(move |event| {
        if matches!(event, tauri::WindowEvent::ThemeChanged(_)) {
            let window = changed.clone();
            // From another thread, so that it waits for the event loop to finish with this event.
            tauri::async_runtime::spawn(async move { set_system_scheme(&window) });
        }
    });
    set_system_scheme(window);
}

#[cfg(windows)]
fn set_system_scheme<R: Runtime>(window: &WebviewWindow<R>) {
    let label = window.label().to_owned();
    let asked = window.with_webview(move |webview| {
        let set = qordia_sys_windows::follow_system_scheme(&webview.controller());
        if let Err(error) = set {
            tracing::warn!(label, %error, "an app's pages keep the desk's colour scheme");
        }
    });
    if let Err(error) = asked {
        tracing::debug!(label = window.label(), %error, "the window closed");
    }
}

/// Whether the window labelled `label` is a module's.
fn is_module(label: &str) -> bool {
    matches!(crate::page_of(label), Some((Kind::Module, _)))
}

/// Draws `frame` on `window`, and its backdrop if it is a module's window, whose title bar then
/// shows the backdrop rather than the frame's colours.
fn draw<R: Runtime>(window: &Window<R>, frame: Frame) {
    let backdrop = if is_module(window.label()) {
        frame.backdrop
    } else {
        Backdrop::None
    };
    let colors = frame.colors.filter(|_| backdrop == Backdrop::None);
    paint(window, colors, backdrop);
}

/// Colours `window`'s title bar and border, or gives them back to the system with `None`, and
/// puts `backdrop` behind it. Windows before 11 keep their own colours, and those before 11 22H2
/// show no backdrop.
#[cfg(windows)]
fn paint<R: Runtime>(window: &Window<R>, colors: Option<FrameColors>, backdrop: Backdrop) {
    use winsafe::{COLORREF, DwmAttr, co};

    let rgb = |color: qordia_core::Srgb8| COLORREF::from_rgb(color.red, color.green, color.blue);
    let system = COLORREF::from(co::CLR::NONE);
    let attributes = [
        DwmAttr::CaptionColor(colors.map_or(system, |c| rgb(c.background))),
        DwmAttr::TextColor(colors.map_or(system, |c| rgb(c.text))),
        DwmAttr::BorderColor(colors.map_or(system, |c| rgb(c.border))),
        DwmAttr::SystemBackdropType(match backdrop {
            Backdrop::None => co::DWMSBT::NONE,
            Backdrop::Mica => co::DWMSBT::MAINWINDOW,
            Backdrop::Acrylic => co::DWMSBT::TRANSIENTWINDOW,
        }),
    ];
    let painted = window
        .hwnd()
        .and_then(|ours| crate::host::system_handle(ours.0));
    let painted = painted.map_err(|error| error.to_string()).and_then(|hwnd| {
        let Some(hwnd) = hwnd else { return Ok(()) };
        let set = attributes
            .into_iter()
            .try_for_each(|attribute| hwnd.DwmSetWindowAttribute(attribute));
        set.map_err(|error| error.to_string())
    });
    if let Err(error) = painted {
        tracing::debug!(label = window.label(), %error, "the system draws the title bar");
    }
}

/// Makes a module's `webview` clear, for `backdrop` to show through, or opaque as any webview's
/// while there is none, so its window never shows what is behind it.
fn clear<R: Runtime>(webview: &Webview<R>, backdrop: Backdrop) {
    let clear = (backdrop != Backdrop::None).then_some(Color(0, 0, 0, 0));
    if let Err(error) = webview.set_background_color(clear) {
        tracing::debug!(label = webview.label(), %error, "cannot clear the webview");
    }
}

#[cfg(not(windows))]
const fn paint<R: Runtime>(_: &Window<R>, _: Option<FrameColors>, _: Backdrop) {}

#[cfg(test)]
mod tests {
    use qordia_core::Srgb8;

    use super::*;

    fn colors(level: u8) -> FrameColors {
        FrameColors {
            background: Srgb8::gray(level),
            text: Srgb8::gray(level),
            border: Srgb8::gray(level),
        }
    }

    fn plain() -> WindowLook {
        WindowLook {
            title: "Blotter".to_owned(),
            by_agent: false,
            icon: None,
            border: None,
            menu: None,
        }
    }

    #[test]
    fn a_window_has_its_own_border_only_where_the_desk_chooses_colours() {
        let desk = DeskFrame::default();
        let bordered = WindowLook {
            border: Some(Srgb8::gray(9)),
            ..plain()
        };
        desk.set_look("app-1", bordered);
        assert_eq!(desk.of("app-1").colors, None, "as under high contrast");

        lock(&desk.0).0.colors = Some(colors(1));
        let bordered = FrameColors {
            border: Srgb8::gray(9),
            ..colors(1)
        };
        assert_eq!(desk.of("app-1").colors, Some(bordered));
        assert_eq!(desk.of("app-2").colors, Some(colors(1)));
    }

    #[test]
    fn a_window_an_agent_changed_has_the_colours_for_agents_if_the_theme_gives_them() {
        let desk = DeskFrame::default();
        let changed = WindowLook {
            by_agent: true,
            ..plain()
        };
        desk.set_look("app-1", changed);
        lock(&desk.0).0.colors = Some(colors(1));
        assert_eq!(desk.of("app-1").colors, Some(colors(1)));
        lock(&desk.0).0.agent_colors = Some(colors(2));
        assert_eq!(desk.of("app-1").colors, Some(colors(2)));
        assert_eq!(desk.of("app-2").colors, Some(colors(1)));
    }
}
