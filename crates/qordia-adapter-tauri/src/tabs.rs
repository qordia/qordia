//! Windows of apps that share a frame, each a tab of it, on Windows (ADR 0030). Which do, the runtime says.
//! A frame is a window of the desk's own that borrows the pages of theirs, and shows the one in front
//! under a strip with their tabs. Their own windows are hidden meanwhile.

mod frames;
mod keys;
mod lending;
mod menu;
mod plan;
mod settling;
mod strip;

use std::sync::{Arc, Mutex, MutexGuard};

use qordia_core::{InstanceId, lock};
use qordia_sys_windows::{FrameNews, on_frame};
use qordia_types::manifest_v1::Allowance;
use qordia_windows::{Arrangement, Out, Tabbing, Tabs, WindowSpec};
use tauri::{AppHandle, Manager, Runtime, WebviewWindow, Window, WindowEvent};
use winsafe::HWND;

use crate::reports::{News, Reports};
use crate::seen::app_of;
use crate::showing::{hwnd_of, made_handle, refused, show_unless_hidden};
use crate::strip_page::is_strip;
use crate::{frame, snapping, window_of};
use plan::Known;

pub(crate) use keys::switch;
pub(crate) use menu::share_menu;
pub(crate) use strip::{aim, failed, invoked};

/// The windows that share frames. Held only to read or write it, and never while a window is asked for
/// anything.
#[derive(Default)]
pub(crate) struct Sharing(Mutex<Known>);

fn known<R: Runtime>(app: &AppHandle<R>) -> MutexGuard<'_, Known> {
    lock(&app.state::<Sharing>().inner().0)
}

/// Has the frames be as the runtime said last, soon.
fn settle_soon<R: Runtime>(app: &AppHandle<R>) {
    let desk = app.clone();
    // It fails only once the desk is closing.
    app.run_on_main_thread(move || settling::settle(&desk)).ok();
}

/// `WindowHost::set_tabs`.
pub(crate) fn set_tabs<R: Runtime>(app: &AppHandle<R>, how: Option<Tabbing>) {
    known(app).how = how;
    settle_soon(app);
}

/// Whether windows can share a frame.
pub(crate) fn are_on<R: Runtime>(app: &AppHandle<R>) -> bool {
    known(app).how.is_some()
}

/// The place among the tabs of the window labelled `label` of what the user drops `across` pixels from its
/// left edge. None if it has no tabs.
pub(crate) fn place_at<R: Runtime>(app: &AppHandle<R>, label: &str, across: i32) -> Option<usize> {
    known(app).frames.get(label)?.place_at(across)
}

/// `WindowHost::arrange`.
pub(crate) fn arrange<R: Runtime>(
    app: &AppHandle<R>,
    arrangement: &Arrangement,
    out: Option<(&InstanceId, Out)>,
) {
    if let Some((instance, out)) = out {
        // First, so that whoever finds that it has left its frame knows where to.
        known(app).out = Some((instance.clone(), out));
    }
    snapping::arrange(app, arrangement);
    settle_soon(app);
}

/// The window of `spec`, an app's, is about to be made.
pub(crate) fn opens<R: Runtime>(app: &AppHandle<R>, spec: &WindowSpec) {
    let mut known = known(app);
    known.loading.insert(spec.instance.clone());
    if spec.tab {
        known.waiting.insert(spec.instance.clone());
    }
    if spec.protection.capture == Allowance::Block {
        known.protected.insert(spec.instance.clone());
    }
}

/// The window of `instance` is there, `window`, and frames may borrow its page. If it `was_tab` before it
/// was made again, and is none now, it shows.
pub(crate) fn opened<R: Runtime>(window: &WebviewWindow<R>, instance: &InstanceId, was_tab: bool) {
    let (own, its) = (window.clone(), instance.clone());
    let ready = window.with_webview(move |webview| {
        let app = own.app_handle();
        let (heard_by, of) = (app.clone(), its.clone());
        let heard = move |is_full| full_screen(&heard_by, &of, is_full);
        let watched = qordia_sys_windows::on_full_screen(&webview.controller(), heard);
        if let Err(error) = watched {
            tracing::warn!(instance = %its, %error, "a page fills only its frame when it is full screen");
        }
        known(app).open.insert(its.clone());
        if was_tab && snapping::arrangement(app).tabs(&its).is_none() {
            stand_alone(&own, &its);
        }
    });
    if let Err(error) = ready {
        tracing::debug!(%instance, %error, "the window closed");
    }
    settle_soon(window.app_handle());
}

/// The page of `instance` has loaded. Once all have, the desk has the time to make the frame that waits.
pub(crate) fn loaded<R: Runtime>(app: &AppHandle<R>, instance: &InstanceId) {
    let is_last = {
        let mut known = known(app);
        known.loading.remove(instance) && known.loading.is_empty()
    };
    if is_last {
        let desk = app.clone();
        // From another thread, so that it waits for the event loop. On this one it is at once, and the
        // windows that it moves tell of that before it is done.
        tauri::async_runtime::spawn(async move { settle_soon(&desk) });
    }
}

/// The page of `instance` has something on the full screen from now on, if it `is_full`: so has its frame
/// while it is in front. Its own window, which Tauri tells, is hidden then.
fn full_screen<R: Runtime>(app: &AppHandle<R>, instance: &InstanceId, is_full: bool) {
    let label = {
        let mut known = known(app);
        if is_full {
            known.full.insert(instance.clone());
        } else {
            known.full.remove(instance);
        }
        known.in_front_of(instance).cloned()
    };
    let frame = label.and_then(|label| app.get_webview_window(&label));
    if let Some(frame) = frame
        && let Err(error) = frames::match_full_screen(app, &frame, instance)
    {
        tracing::warn!(%instance, %error, "a page is not full screen");
    }
}

/// `WindowHost::show`, of the window of an app that was to open as a tab: it shows by itself.
pub(crate) fn no_tab<R: Runtime>(
    own: &WebviewWindow<R>,
    instance: &InstanceId,
) -> tauri::Result<()> {
    let (window, instance) = (own.clone(), instance.clone());
    own.app_handle()
        .run_on_main_thread(move || stand_alone(&window, &instance))
}

/// Shows the window of `instance`, `own`, by itself.
fn stand_alone<R: Runtime>(own: &WebviewWindow<R>, instance: &InstanceId) {
    let done = settling::lower(own, instance).and_then(|()| show_unless_hidden(own));
    if let Err(error) = done {
        tracing::warn!(%instance, %error, "a window stays hidden");
    }
}

/// The windows of `instances` are to close: what shows in the place of one that is a tab does so first.
pub(crate) fn closing<R: Runtime>(app: &AppHandle<R>, instances: &[InstanceId]) {
    {
        // All at once, as the main thread may look at any moment.
        let mut known = known(app);
        for instance in instances {
            known.closes(instance);
        }
    }
    settle_soon(app);
}

/// Closes the windows of `tabs`, as the user asked.
fn close<R: Runtime>(app: &AppHandle<R>, tabs: &[InstanceId]) {
    closing(app, tabs);
    let reports = app.state::<Arc<Reports>>();
    for tab in tabs.iter().filter(|tab| !reports.close_rebuilt(tab)) {
        let closed = window_of(app, tab).map(|own| own.close());
        if let Some(Err(error)) = closed {
            tracing::warn!(instance = %tab, %error, "a tab does not close");
        }
    }
}

/// The page of `instance` ended, and its webview with it. No frame can borrow it until it is made again.
pub(crate) fn ended<R: Runtime>(app: &AppHandle<R>, instance: &InstanceId) {
    known(app).open.remove(instance);
}

/// The window of `instance` is gone, and its page with it. If it `is_remade`, its tab waits for it.
pub(crate) fn gone<R: Runtime>(app: &AppHandle<R>, instance: &InstanceId, is_remade: bool) {
    if is_remade {
        frames::retire_ended(app);
    }
    {
        let mut known = known(app);
        known.full.remove(instance);
        if is_remade {
            known.returns(instance);
            known.open.remove(instance);
        } else {
            known.closes(instance);
        }
    }
    lending::give_back(instance);
    settle_soon(app);
}

/// The window of `instance` looks as the desk has asked: so does its tab, and its frame while it is in
/// front.
pub(crate) fn dressed<R: Runtime>(app: &AppHandle<R>, instance: &InstanceId) -> tauri::Result<()> {
    let (app, instance) = (app.clone(), instance.clone());
    app.clone().run_on_main_thread(move || {
        let found = {
            let known = known(&app);
            let label = known.lent.get(&instance).cloned();
            label.map(|label| (label, known.in_front_of(&instance).is_some()))
        };
        let Some((label, is_front)) = found else {
            return;
        };
        if is_front
            && let Some(frame) = app.get_webview_window(&label)
            && let Err(error) = frames::redress(&app, &frame, &instance)
        {
            tracing::warn!(label, %error, "a window looks as before");
        }
        strip::tell(&app, &label);
    })
}

/// Whether the window of `instance` is hidden, as its page is a tab or is to be one.
pub(crate) fn is_hidden<R: Runtime>(app: &AppHandle<R>, instance: &InstanceId) -> bool {
    known(app).is_hidden(instance)
}

/// Whether it is, and no frame shows it, so that the user sees it nowhere.
pub(crate) fn waits<R: Runtime>(app: &AppHandle<R>, instance: &InstanceId) -> bool {
    known(app).waits(instance)
}

/// The frame that has the page of `instance`.
pub(crate) fn frame_of<R: Runtime>(
    app: &AppHandle<R>,
    instance: &InstanceId,
) -> Option<WebviewWindow<R>> {
    let label = known(app).lent.get(instance).cloned()?;
    app.get_webview_window(&label)
}

/// The window of `instance` tells that it gained or lost the keyboard, as `focused` says. In a frame that is
/// for the window in front, whatever of the frame has the keyboard: its strip and each page tell for
/// themselves, in any order.
pub(crate) fn focused<R: Runtime>(app: &AppHandle<R>, instance: InstanceId, focused: bool) {
    let found = {
        let known = known(app);
        let frame = known.frame_of(&instance);
        frame.and_then(|(label, frame)| Some((label.clone(), frame.front.clone()?)))
    };
    let (instance, focused) = match found {
        Some((label, front)) => (front, is_foreground(app, &label)),
        None => (instance, focused),
    };
    if focused {
        snapping::raise_others(app, &instance);
    }
    app.state::<Arc<Reports>>().focus(instance, focused);
}

/// Whether the window labelled `label` has the keyboard, in whatever part of it.
fn is_foreground<R: Runtime>(app: &AppHandle<R>, label: &str) -> bool {
    let window = app.get_webview_window(label);
    let hwnd = window.as_ref().and_then(hwnd_of);
    hwnd.is_some() && HWND::GetForegroundWindow() == hwnd
}

/// The app instance that the groups know the window labelled `label` by, if the user sees any page of an
/// app there: not one that is hidden, as its page is a tab or is to be one.
pub(crate) fn known_as<R: Runtime>(app: &AppHandle<R>, label: &str) -> Option<InstanceId> {
    let known = known(app);
    if let Some(frame) = known.frames.get(label) {
        let tabs = frame.tabs.as_ref().filter(|_| frame.front.is_some())?;
        return Some(tabs.known_as().clone());
    }
    app_of(label).filter(|own| !known.is_hidden(own))
}

/// The app instance whose page shows in the window labelled `label`: in a frame, the one in front.
pub(crate) fn shown_in<R: Runtime>(app: &AppHandle<R>, label: &str) -> Option<InstanceId> {
    match known(app).frames.get(label) {
        Some(frame) => frame.front.clone(),
        None => app_of(label),
    }
}

/// The user, or an app for them, wants the keyboard in the page of `instance`, if it is a tab or is to be one:
/// it gets that once it is in front, also from the strip above it.
pub(crate) fn wants_keyboard<R: Runtime>(app: &AppHandle<R>, instance: &InstanceId) {
    let mut known = known(app);
    if known.is_hidden(instance) {
        known.wanted = Some(instance.clone());
        // Before the frames settle, which on the main thread is at once.
        drop(known);
        settle_soon(app);
    }
}

/// Hears of `window`, if it is a frame that the event loop has just made: where it goes its page goes too,
/// which gets the keyboard for it.
pub(crate) fn window_ready<R: Runtime>(window: &Window<R>) {
    let label = window.label().to_owned();
    if !is_strip(&label) {
        return;
    }
    let Some(hwnd) = made_handle(window) else {
        return;
    };
    let app = window.app_handle().clone();
    let its = label.clone();
    let heard = move |what| {
        let Some(frame) = app.get_webview_window(&its) else {
            return;
        };
        if let Err(error) = heard(&frame, what) {
            tracing::warn!(label = its, %error, "a page is not where its tab is");
        }
    };
    if let Err(error) = on_frame(hwnd.ptr().addr(), heard) {
        tracing::warn!(label, %error, "the pages of tabs stay where they are");
    }
}

fn heard<R: Runtime>(frame: &WebviewWindow<R>, what: FrameNews) -> tauri::Result<()> {
    if what == FrameNews::Menu {
        menu::open(frame);
        return Ok(());
    }
    let front = shown_in(frame.app_handle(), frame.label());
    match (what, front.as_ref().and_then(lending::page)) {
        (FrameNews::Placed, Some(page)) => lending::fit(&page, frame),
        (FrameNews::Keyboard, Some(page)) => page.focus().map_err(refused),
        _ => Ok(()),
    }
}

/// What happened to the window labelled `label`, if it is a frame: so it did to the window of each of its
/// tabs.
pub(crate) fn window_event<R: Runtime>(app: &AppHandle<R>, label: &str, event: &WindowEvent) {
    if !is_strip(label) {
        return;
    }
    let tabs = known(app).tabs_in(label).cloned();
    let windows = tabs.iter().flat_map(Tabs::windows);
    match event {
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            let windows: Vec<InstanceId> = windows.cloned().collect();
            close(app, &windows);
        }
        WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
            if let (Some(tabs), Some(window)) = (&tabs, app.get_webview_window(label)) {
                snapping::changed(&window, tabs.known_as());
            }
            let reports = app.state::<Arc<Reports>>();
            for tab in windows {
                reports.add(tab.clone(), News::Changed);
            }
        }
        WindowEvent::Focused(has_it) => {
            if let Some(front) = shown_in(app, label) {
                focused(app, front, *has_it);
            }
        }
        WindowEvent::ScaleFactorChanged { .. } => frame::rescaled(app, label),
        WindowEvent::Destroyed => {
            known(app).frames.remove(label);
            frame::gone(app, label);
        }
        _ => {}
    }
}
