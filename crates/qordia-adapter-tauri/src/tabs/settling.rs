//! Having the frames show the tabs that the runtime wants in them. All of it is for the main thread,
//! which owns the windows. Tauri hands out its events one after another, so nothing here begins again
//! before it is done.

use std::sync::Arc;

use qordia_core::InstanceId;
use qordia_windows::{Out, Tabs};
use tauri::{AppHandle, Manager, Runtime, WebviewWindow};

use super::lending::{at_own_size, borrow, fit, give_back, page, stand_in};
use super::plan::Plan;
use super::{is_foreground, known, shown_in, strip};
use crate::frame::{DeskFrame, dress};
use crate::protect::is_out_of_captures;
use crate::reports::{News, Reports};
use crate::screen::{physical, put};
use crate::seen::seen;
use crate::showing::{handle, hide, refused, show_unless_hidden};
use crate::strip_page::HEIGHT;
use crate::{snapping, window_of};

/// Which window has the keyboard as the pages change places.
struct Keyboard {
    /// The one whose page showed where the keyboard was, if the page had it, and not the strip above.
    page: Option<InstanceId>,
    /// The one that is to have it.
    heir: Option<InstanceId>,
}

impl Keyboard {
    fn now<R: Runtime>(app: &AppHandle<R>, plan: &Plan) -> Self {
        let holder = holder(app);
        let has_it = |holder: &InstanceId| page(holder).is_none_or(|page| page.has_keyboard());
        let page = holder.clone().filter(has_it);
        let heir = known(app).heir(holder, plan);
        Self { page, heir }
    }
}

/// The window whose page shows in the one that has the keyboard, if that is an app's.
fn holder<R: Runtime>(app: &AppHandle<R>) -> Option<InstanceId> {
    let mut labels = app.webview_windows().into_keys();
    shown_in(app, &labels.find(|label| is_foreground(app, label))?)
}

/// Has the windows share frames as the runtime said last. The pages change places in an order that leaves
/// nothing empty in sight: those that come show before those that go hide.
pub(super) fn settle<R: Runtime>(app: &AppHandle<R>) {
    let arrangement = snapping::arrangement(app);
    let (plan, has_failed) = {
        let mut known = known(app);
        let plan = known.plan(&arrangement);
        (plan, core::mem::take(&mut known.has_failed))
    };
    for tabs in &plan.missing {
        if has_failed {
            no_frame(app, tabs);
        } else {
            strip::build(app);
        }
    }
    let keyboard = Keyboard::now(app, &plan);
    for (label, tabs) in &plan.frames {
        report(label, turn(app, label, tabs.shown()));
    }
    for (instance, out) in &plan.leaving {
        let left = leave(app, instance, *out, &keyboard);
        report(&instance.to_string(), left);
    }
    for (label, tabs) in &plan.frames {
        report(label, gather(app, label, tabs, &keyboard));
        strip::tell(app, label);
    }
    // Once each page is where it stays.
    for (label, _) in &plan.frames {
        report(label, unprotect(app, label));
    }
    for label in &plan.idle {
        report(label, retire(app, label));
    }
}

/// There is no frame for `tabs` to share, so the runtime hears that they are none.
pub(super) fn no_frame<R: Runtime>(app: &AppHandle<R>, tabs: &Tabs) {
    let reports = app.state::<Arc<Reports>>();
    for tab in tabs.windows() {
        reports.add(tab.clone(), News::NotTab);
    }
}

fn report(what: &str, done: tauri::Result<()>) {
    if let Err(error) = done {
        tracing::warn!(what, %error, "windows do not share a frame as the desk has it");
    }
}

/// Has the frame labelled `label` show the page of `to`, if it has that, in place of the one it shows.
fn turn<R: Runtime>(app: &AppHandle<R>, label: &str, to: &InstanceId) -> tauri::Result<()> {
    let from = {
        let mut known = known(app);
        let has_it = known.has(label, to);
        let frame = known.frames.get_mut(label).filter(|_| has_it);
        // Before the other hides, which has the system ask who gets the keyboard.
        frame.map(|frame| frame.front.replace(to.clone()))
    };
    let (Some(from), Some(new), Some(frame)) = (from, page(to), app.get_webview_window(label))
    else {
        return Ok(());
    };
    // Also for one that was in front, as a tab that leaves has the frame at its own place.
    match_full_screen(app, &frame, to)?;
    if from.as_ref() == Some(to) {
        return Ok(());
    }
    fit(&new, &frame)?;
    new.show(true).map_err(refused)?;
    if let Some(old) = from.as_ref().and_then(page) {
        // One whose page has just gone hides nothing.
        report(label, old.show(false).map_err(refused));
    }
    redress(app, &frame, to)?;
    if is_foreground(app, label) {
        // Nothing else tells, if the user picked it in the strip and stays there.
        app.state::<Arc<Reports>>().focus(to.clone(), true);
    }
    Ok(())
}

/// Has `frame` look as the window of `front` was last asked to.
pub(super) fn redress<R: Runtime>(
    app: &AppHandle<R>,
    frame: &WebviewWindow<R>,
    front: &InstanceId,
) -> tauri::Result<()> {
    let own = window_of(app, front);
    let look = own.and_then(|own| app.state::<DeskFrame>().look(own.label()));
    look.map_or(Ok(()), |look| dress(frame, front, look))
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

/// Has the window of `instance` show its page itself again, where `out` says or where its frame is. One that
/// is closing gets its page back unseen.
fn leave<R: Runtime>(
    app: &AppHandle<R>,
    instance: &InstanceId,
    out: Option<Out>,
    keyboard: &Keyboard,
) -> tauri::Result<()> {
    let (label, is_open) = {
        let mut known = known(app);
        (known.returns(instance), known.open.contains(instance))
    };
    give_back(instance);
    let Some(own) = window_of(app, instance).filter(|_| is_open) else {
        return Ok(());
    };
    let frame = label.and_then(|label| app.get_webview_window(&label));
    if let Some(frame) = &frame {
        stand_in(frame, &own)?;
    } else {
        lower(&own, instance)?;
    }
    if let Some(out) = out {
        at_own_size(&own)?;
        let spot = match out {
            Out::At(spot) => Some(spot),
            Out::Held => snapping::in_hand(&own),
        };
        if let Some(spot) = spot {
            put(&own, spot)?;
        }
    }
    if known(app).full.contains(instance) {
        own.set_fullscreen(true)?;
    }
    show_unless_hidden(&own)?;
    if keyboard.heir.as_ref() == Some(instance) {
        activate(&own)?;
    }
    if out == Some(Out::Held) {
        snapping::go_on(&own, instance)?;
    }
    let reports = app.state::<Arc<Reports>>();
    reports.add(instance.clone(), News::Changed);
    Ok(())
}

/// Takes the room for a strip from `own`, the window of `instance`, if it still waits to be a tab.
pub(super) fn lower<R: Runtime>(
    own: &WebviewWindow<R>,
    instance: &InstanceId,
) -> tauri::Result<()> {
    if !known(own.app_handle()).waiting.remove(instance) {
        return Ok(());
    }
    let (is_maximised, mut size) = (own.is_maximized()?, own.inner_size()?);
    let strip = physical(HEIGHT, own.scale_factor()?).cast_unsigned();
    size.height = size.height.saturating_sub(strip);
    own.set_size(size)?;
    // Another size ends that.
    if is_maximised {
        own.maximize()?;
    }
    Ok(())
}

/// Has the frame labelled `label` borrow the pages of `tabs` that it does not have yet, and show the one
/// in front.
fn gather<R: Runtime>(
    app: &AppHandle<R>,
    label: &str,
    tabs: &Tabs,
    keyboard: &Keyboard,
) -> tauri::Result<()> {
    let new = known(app).newcomers(label, tabs);
    let Some(frame) = app.get_webview_window(label) else {
        return Ok(());
    };
    if !place(app, &frame, tabs)? {
        return Ok(());
    }
    let owners = new.iter();
    let owners = owners.filter_map(|instance| take_in(app, instance, &frame));
    let owners: Vec<WebviewWindow<R>> = owners.collect();
    // Whatever fails, the windows of `owners` have no page to show any more.
    report(label, turn(app, label, tabs.shown()));
    show_unless_hidden(&frame)?;
    let heir = keyboard.heir.as_ref();
    let is_heir = heir.is_some_and(|heir| tabs.windows().contains(heir));
    if is_heir {
        // Before the window that had it hides, which would give it to any other.
        activate(&frame)?;
    }
    for own in &owners {
        at_own_size(own)?;
        hide(own)?;
    }
    let wanted = known(app).wanted.take_if(|wanted| wanted == tabs.shown());
    let was_in = keyboard.page.as_ref().filter(|_| is_heir);
    if wanted.is_some() {
        frame.set_focus()?;
    }
    if (wanted.is_some() || was_in.is_some_and(|page| page != tabs.shown()))
        && let Some(front) = page(tabs.shown())
    {
        front.focus().map_err(refused)?;
    }
    let reports = app.state::<Arc<Reports>>();
    for tab in new {
        reports.add(tab, News::Changed);
    }
    Ok(())
}

/// Keeps `frame` out of screenshots if the page of `instance` is to stay out of them. Answers whether it may
/// have that page.
fn protect<R: Runtime>(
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
fn unprotect<R: Runtime>(app: &AppHandle<R>, label: &str) -> tauri::Result<()> {
    let is_free = known(app).unprotects(label);
    let frame = app.get_webview_window(label).filter(|_| is_free);
    frame.map_or(Ok(()), |frame| frame.set_content_protected(false))
}

/// Puts `frame`, if it is a new one, where the window is that the groups know `tabs` by. Answers whether it
/// is in its place, as that window may still be opening.
fn place<R: Runtime>(
    app: &AppHandle<R>,
    frame: &WebviewWindow<R>,
    tabs: &Tabs,
) -> tauri::Result<bool> {
    let (is_placed, is_open) = {
        let known = known(app);
        let frame = known.frames.get(frame.label());
        let is_placed = frame.is_some_and(|frame| frame.is_placed);
        (is_placed, known.open.contains(tabs.known_as()))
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

/// Has `frame` borrow the page of the window of `instance`, from another frame if that has it. Answers the
/// window, which is empty then. If it keeps its page, the runtime hears that it is no tab.
fn take_in<R: Runtime>(
    app: &AppHandle<R>,
    instance: &InstanceId,
    frame: &WebviewWindow<R>,
) -> Option<WebviewWindow<R>> {
    known(app).returns(instance);
    give_back(instance);
    let own = window_of(app, instance)?;
    let borrowed = match protect(app, frame, instance) {
        Ok(true) => borrow(&own, instance, frame),
        failed => failed,
    };
    match borrowed {
        Ok(true) => {
            known(app).lends(instance, frame.label());
            Some(own)
        }
        failed => {
            tracing::warn!(%instance, ?failed, "a window's page cannot be a tab");
            let reports = app.state::<Arc<Reports>>();
            reports.add(instance.clone(), News::NotTab);
            None
        }
    }
}

/// Gives `window` the keyboard, unless the desk hides it or it is minimised.
fn activate<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<()> {
    if let Some(hwnd) = handle(window)?.filter(|hwnd| hwnd.IsWindowVisible() && !hwnd.IsIconic()) {
        hwnd.SetForegroundWindow();
    }
    Ok(())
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
fn retire<R: Runtime>(app: &AppHandle<R>, label: &str) -> tauri::Result<()> {
    known(app).frames.remove(label);
    let Some(frame) = app.get_webview_window(label) else {
        return Ok(());
    };
    hide(&frame)?;
    frame.destroy()
}
