//! The windows that show the pages of others, and the strips of tabs in them.

use std::sync::Arc;
use std::thread;

use qordia_core::{InstanceId, Srgb8, hex};
use qordia_sys_windows::ask_for_menu;
use qordia_types::strip_v1::{
    StripAction, StripAsk, StripChannel, StripLayout, StripMenu, StripState, StripTab,
};
use qordia_windows::{Kind, PageFailure, Size, TabAsk, TabLook, Tabs, WindowLook};
use tauri::ipc::{Channel, Invoke};
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, Runtime, Webview, WebviewUrl, WebviewWindowBuilder};

use super::frames::look_of;
use super::plan::Lost;
use super::settling::no_frame;
use super::{close, known, settle_soon};
use crate::environment::{Profile, build_window};
use crate::reports::{News, Reports};
use crate::showing::hwnd_of;
use crate::strip_page::{HEIGHT, PATH};
use crate::theme::THEME_SCHEME;
use crate::webview::address;
use crate::{desk, scheme_origin};

/// Makes a frame more on a worker, hidden. It is of use once its strip has loaded.
pub(super) fn build<R: Runtime>(app: &AppHandle<R>) {
    let (app, label) = (app.clone(), known(app).add_frame());
    tauri::async_runtime::spawn_blocking(move || {
        let Err(error) = open(&app, &label) else {
            return;
        };
        tracing::warn!(label, error, "cannot make a window for tabs");
        known(&app).has_failed = true;
        drop_frame(&app, &label);
    });
}

fn open<R: Runtime>(app: &AppHandle<R>, label: &str) -> Result<(), String> {
    let page = address(&format!("{}{PATH}", scheme_origin(THEME_SCHEME)));
    let page = page.map_err(|error| error.to_string())?;
    let (stays, least) = (page.clone(), Size::min(Kind::App));
    let height = f64::from(least.height()) + f64::from(HEIGHT);
    let builder = WebviewWindowBuilder::new(app, label, WebviewUrl::External(page))
        .visible(false)
        .focused(false)
        .min_inner_size(least.width().into(), height)
        .on_navigation(move |url| *url == stays)
        .on_new_window(|_, _| NewWindowResponse::Deny);
    build_window(builder, &Profile::desk(), app).map(drop)
}

/// The page of the strip labelled `label` failed as `how` says. It loads again and asks for its tabs, while
/// their pages go on. If it goes on failing they get their windows back.
pub(crate) fn failed<R: Runtime>(app: &AppHandle<R>, label: &str, how: PageFailure) {
    if how == PageFailure::BrowserEnded {
        ended(app, label);
        return;
    }
    let (app, label) = (app.clone(), label.to_owned());
    tauri::async_runtime::spawn_blocking(move || {
        let wait = {
            let mut known = known(&app);
            // One that has just gone fails nobody.
            let Some(frame) = known.frames.get_mut(&label) else {
                return;
            };
            desk(&app).and_then(|desk| desk.strip_failed(&mut frame.retries))
        };
        if let Some(wait) = wait {
            thread::sleep(wait);
            if let Some(window) = app.get_webview_window(&label) {
                window.reload().ok();
            }
            return;
        }
        let tabs = {
            let mut known = known(&app);
            if let Some(frame) = known.frames.get_mut(&label) {
                frame.lost = Some(Lost::Failing);
            }
            known.tabs_in(&label).cloned()
        };
        if let Some(tabs) = tabs {
            // Their pages leave it before it goes.
            no_frame(&app, &tabs);
        } else {
            known(&app).has_failed = true;
            drop_frame(&app, &label);
        }
    });
}

/// The page of the strip labelled `label` ended with the browser process. So did those below it, and it stays
/// in sight until the first of any app is made again.
fn ended<R: Runtime>(app: &AppHandle<R>, label: &str) {
    if let Some(frame) = known(app).frames.get_mut(label) {
        frame.lost = Some(Lost::Ended);
    }
}

/// Has the frame labelled `label` go, which has no page of an app.
fn drop_frame<R: Runtime>(app: &AppHandle<R>, label: &str) {
    known(app).frames.remove(label);
    if let Some(window) = app.get_webview_window(label) {
        window.destroy().ok();
    }
    settle_soon(app);
}

/// Has the strip of the frame labelled `label` show its tabs as they are now, or none while it waits for some.
pub(super) fn tell<R: Runtime>(app: &AppHandle<R>, label: &str) {
    let tabs = known(app).tabs_in(label).cloned();
    let windows = tabs.iter().flat_map(Tabs::windows);
    let shown = windows.map(|instance| tab(instance, look_of(app, instance)));
    let shown = shown.collect();
    let told = {
        let mut known = known(app);
        let how = known.how.clone();
        let (Some(how), Some(frame)) = (how, known.frames.get_mut(label)) else {
            return;
        };
        let state = StripState {
            lang: how.text.lang,
            label: how.text.tabs,
            close: how.close_buttons.then_some(how.text.close),
            tabs: shown,
            shown: tabs.map(|tabs| tabs.shown().to_string()),
            drop_at: frame.drop_at,
        };
        if frame.told.as_ref() == Some(&state) {
            return;
        }
        frame.told = Some(state.clone());
        frame.strip.clone().map(|strip| (strip, state))
    };
    if let Some((strip, state)) = told
        && let Err(error) = strip.send(state)
    {
        tracing::debug!(label, %error, "a strip is gone");
    }
}

fn tab(instance: &InstanceId, look: Option<WindowLook>) -> StripTab {
    let WindowLook { by_agent, tab, .. } = look.unwrap_or_default();
    let TabLook {
        title,
        icon,
        channel,
    } = tab;
    let channel = channel.map(|(name, Srgb8 { red, green, blue })| StripChannel {
        color: format!("#{}", hex(&[red, green, blue])),
        name,
    });
    StripTab {
        instance_id: instance.to_string(),
        title,
        icon,
        channel,
        by_agent,
    }
}

/// Runs a call of a strip's page, which only the windows of strips may make.
pub(crate) fn invoked<R: Runtime>(invoke: Invoke<R>) -> bool {
    let calls: fn(Invoke<R>) -> bool = tauri::generate_handler![watch_strip, lay_strip, ask_strip];
    calls(invoke)
}

/// `watch_strip`: what the strip shows goes down `channel`, now and after each change.
#[tauri::command]
async fn watch_strip<R: Runtime>(webview: Webview<R>, channel: Channel<StripState>) {
    let app = webview.app_handle();
    if let Some(frame) = known(app).frames.get_mut(webview.label()) {
        frame.strip = Some(channel);
        // One that has loaded again knows nothing.
        frame.told = None;
    }
    settle_soon(app);
}

/// `lay_strip`: where the strip shows its tabs, after each change.
#[tauri::command]
async fn lay_strip<R: Runtime>(webview: Webview<R>, layout: StripLayout) {
    if let Some(frame) = known(webview.app_handle()).frames.get_mut(webview.label()) {
        frame.middles = layout.middles;
    }
}

/// Has the strip in the window labelled `label`, if it has one, mark the `place` among its tabs that the
/// window would get which the user holds over them, or none.
pub(crate) fn aim<R: Runtime>(app: &AppHandle<R>, label: &str, place: Option<usize>) {
    if let Some(frame) = known(app).frames.get_mut(label) {
        frame.drop_at = place.and_then(|place| u32::try_from(place).ok());
    }
    tell(app, label);
}

/// Has the runtime hear that the user asks `what` of the tab of `instance`.
pub(super) fn asks<R: Runtime>(app: &AppHandle<R>, instance: InstanceId, what: TabAsk) {
    let reports = app.state::<Arc<Reports>>();
    reports.add(instance, News::TabAsked(what));
}

/// Brings the tab of `instance` to the front, and gives its page the keyboard.
pub(super) fn enter<R: Runtime>(app: &AppHandle<R>, instance: &InstanceId) {
    let is_front = {
        let mut known = known(app);
        known.wanted = Some(instance.clone());
        known.in_front_of(instance).is_some()
    };
    if is_front {
        // Nothing else changes.
        settle_soon(app);
    } else {
        asks(app, instance.clone(), TabAsk::Show);
    }
}

/// `ask_strip`: what the user asks of one of the strip's tabs. Of any other it does nothing, as the tab may
/// have just gone.
#[tauri::command]
async fn ask_strip<R: Runtime>(webview: Webview<R>, ask: StripAsk) {
    let (app, label) = (webview.app_handle(), webview.label());
    let Ok(instance) = InstanceId::parse(&ask.instance_id) else {
        return;
    };
    let is_in = |tabs: &Tabs| tabs.windows().contains(&instance);
    if !known(app).tabs_in(label).is_some_and(is_in) {
        return;
    }
    let index = ask.index.and_then(|index| usize::try_from(index).ok());
    match (ask.what, ask.menu, index) {
        (StripAction::Show, ..) => asks(app, instance, TabAsk::Show),
        (StripAction::Page, ..) => enter(app, &instance),
        (StripAction::Close, ..) => close(app, &[instance]),
        (StripAction::Drag, ..) => asks(app, instance, TabAsk::Drag),
        (StripAction::Place, _, Some(index)) => asks(app, instance, TabAsk::Place(index)),
        (StripAction::Menu, Some(menu), _) => open_menu(app, label, instance, menu),
        // It says too little.
        (StripAction::Place | StripAction::Menu, ..) => {}
    }
}

/// Has the system open the menu of the tab of `instance`, in the frame labelled `label`, where `menu` says.
fn open_menu<R: Runtime>(app: &AppHandle<R>, label: &str, instance: InstanceId, menu: StripMenu) {
    known(app).menu = Some((instance, menu));
    let window = app.get_webview_window(label);
    let hwnd = window.as_ref().and_then(hwnd_of);
    if let Some(Err(error)) = hwnd.map(|hwnd| ask_for_menu(hwnd.ptr().addr())) {
        tracing::warn!(label, %error, "a tab has no menu");
    }
}
