//! The frames themselves: where they are, how they look, whether screenshots show them, and what becomes of
//! one that has no tabs any more. All of it is for the main thread, which owns the windows.

use qordia_core::InstanceId;
use qordia_windows::{TabLook, Tabs, WindowLook};
use tauri::{AppHandle, Manager, Runtime, WebviewWindow};

use super::lending::stand_in;
use super::settling::report;
use super::{is_foreground, known, settle_soon, strip};
use crate::frame::{DeskFrame, dress};
use crate::protect::is_out_of_captures;
use crate::seen::seen;
use crate::showing::hide;
use crate::{snapping, window_of};

/// How the window of `instance` is to look. Until the desk has said, that is with the title that it opened with.
pub(super) fn look_of<R: Runtime>(app: &AppHandle<R>, instance: &InstanceId) -> Option<WindowLook> {
    let own = window_of(app, instance)?;
    let said = app.state::<DeskFrame>().look(own.label());
    said.or_else(|| {
        let title = own.title().ok()?;
        let tab = TabLook {
            title: title.clone(),
            ..TabLook::default()
        };
        Some(WindowLook {
            title,
            tab,
            ..WindowLook::default()
        })
    })
}

/// Has `frame` look as the window of `front` is to.
pub(super) fn redress<R: Runtime>(
    app: &AppHandle<R>,
    frame: &WebviewWindow<R>,
    front: &InstanceId,
) -> tauri::Result<()> {
    look_of(app, front).map_or(Ok(()), |look| dress(frame, front, look))
}

/// Has `frame` be full screen while the page of `front` has something there.
pub(super) fn match_full_screen<R: Runtime>(
    app: &AppHandle<R>,
    frame: &WebviewWindow<R>,
    front: &InstanceId,
) -> tauri::Result<()> {
    let is_full = known(app).full.contains(front);
    if frame.is_fullscreen()? == is_full {
        return Ok(());
    }
    frame.set_fullscreen(is_full)
}

/// Keeps `frame` out of screenshots if the page of `instance` is to stay out of them. Answers whether it may
/// have that page.
pub(super) fn protect<R: Runtime>(
    app: &AppHandle<R>,
    frame: &WebviewWindow<R>,
    instance: &InstanceId,
) -> tauri::Result<bool> {
    {
        let known = known(app);
        let its = known.frames.get(frame.label());
        if !known.protected.contains(instance) || its.is_some_and(|its| its.is_protected) {
            return Ok(true);
        }
    }
    frame.set_content_protected(true)?;
    if !is_out_of_captures(frame) {
        return Ok(false);
    }
    if let Some(its) = known(app).frames.get_mut(frame.label()) {
        its.is_protected = true;
    }
    Ok(true)
}

/// Lets screenshots show the frame labelled `label` again, if they do not and it has no page left that is to
/// stay out of them.
pub(super) fn unprotect<R: Runtime>(app: &AppHandle<R>, label: &str) -> tauri::Result<()> {
    let is_free = known(app).unprotects(label);
    let frame = app.get_webview_window(label).filter(|_| is_free);
    frame.map_or(Ok(()), |frame| frame.set_content_protected(false))
}

/// Puts `frame`, if it is a new one, where the window is that the groups know `tabs` by. Answers whether it
/// is in its place, as that window or the one in front may still be opening.
pub(super) fn place<R: Runtime>(
    app: &AppHandle<R>,
    frame: &WebviewWindow<R>,
    tabs: &Tabs,
) -> tauri::Result<bool> {
    let (is_placed, is_open) = {
        let known = known(app);
        let frame = known.frames.get(frame.label());
        let is_placed = frame.is_some_and(|frame| frame.is_placed);
        let mut needed = [tabs.known_as(), tabs.shown()].into_iter();
        (is_placed, needed.all(|tab| known.open.contains(tab)))
    };
    if is_placed {
        return Ok(true);
    }
    let Some(from) = seen(app, tabs.known_as()).filter(|_| is_open) else {
        return Ok(false);
    };
    stand_in(&from, frame)?;
    // One that is made again after WebView2 ended has no window left to tell.
    if snapping::is_minimised(app, tabs.known_as()) {
        frame.minimize()?;
    }
    if let Some(frame) = known(app).frames.get_mut(frame.label()) {
        frame.is_placed = true;
    }
    Ok(true)
}

/// Has the frames go that ended with the browser process, as the first page of any is made again. The one that
/// the user was in gets the keyboard back in the frame that takes its place.
pub(super) fn retire_ended<R: Runtime>(app: &AppHandle<R>) {
    let ended = known(app).ended();
    for (label, front) in ended {
        if is_foreground(app, &label) {
            known(app).wanted = front;
        }
        report(&label, retire(app, &label));
    }
}

/// The frame labelled `label` has no page any more.
pub(super) fn retire<R: Runtime>(app: &AppHandle<R>, label: &str) -> tauri::Result<()> {
    known(app).frames.remove(label);
    let Some(frame) = app.get_webview_window(label) else {
        return Ok(());
    };
    hide(&frame)?;
    frame.destroy()
}

/// The frame labelled `label` waits for the next tabs, out of sight, and its strip says nothing of the last ones.
/// Another takes its place if it is not at its own place.
pub(super) fn rest<R: Runtime>(app: &AppHandle<R>, label: &str) -> tauri::Result<()> {
    let Some(frame) = app.get_webview_window(label) else {
        return Ok(());
    };
    if snapping::at_own_place(&frame).is_none() {
        // The system would show it as it goes back there for the next tabs.
        retire(app, label)?;
        settle_soon(app);
        return Ok(());
    }
    strip::tell(app, label);
    if frame.is_visible()? {
        hide(&frame)?;
    }
    unprotect(app, label)
}
