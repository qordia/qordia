//! What the host reports about app windows. The event loop and the workers that build windows
//! only note which windows have news; one thread then has the main one look at them, and reports to the
//! runtime.
//! So reports come in order, a window dragged across the screen reports at most once a frame,
//! and the event loop never waits for the desktop agent.

use std::collections::BTreeMap;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use qordia_core::{InstanceId, lock};
use qordia_windows::{Area, Corner, HostError, HostEvent, Kind, PageFailure, Size, WindowState};
#[cfg(windows)]
use qordia_windows::{DragEnd, MenuPick, TabAsk};
use tauri::{AppHandle, Manager, PhysicalPosition, Runtime, WebviewWindow};

use crate::brand::Brand;
use crate::environment::answered;
use crate::screen::{area, dpi};
use crate::seen::seen;
use crate::strip_page;
use crate::{desk, page_of, pages};

/// How long news gathers before it is reported: a frame at 60 Hz.
const FRAME: Duration = Duration::from_millis(16);

/// What happened to a window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum News {
    Opened,
    OpenFailed(HostError),
    /// It moved, changed size, or gained or lost the keyboard.
    Changed,
    Closed,
    /// The user closed a module's window, which stays open.
    CloseRequested,
    PageFailed(PageFailure),
    Rebuilt,
    /// The user said yes or no.
    Answered(bool),
    /// The user took hold of it.
    #[cfg(windows)]
    DragBegan,
    /// Their drag of it `with` the windows of its group, itself too, is over.
    #[cfg(windows)]
    DragEnded {
        with: Vec<InstanceId>,
        end: DragEnd,
    },
    /// The user picked something of the desk's in its system menu.
    #[cfg(windows)]
    Picked(MenuPick),
    /// The user asked this of it, as a tab.
    #[cfg(windows)]
    TabAsked(TabAsk),
    /// It cannot be a tab.
    #[cfg(windows)]
    NotTab,
}

#[derive(Debug, Default)]
struct Pending {
    /// News not yet reported, oldest first, and none of it twice: the last to come stays.
    news: Vec<(InstanceId, News)>,
    /// The window with the keyboard. Tauri's own `is_focused` is false while its webview has it.
    focused: Option<InstanceId>,
    /// The windows being made again, and whether each is to close once it is.
    rebuilding: BTreeMap<InstanceId, bool>,
    /// Those who wait until the runtime has the news there is.
    waiting: Vec<SyncSender<()>>,
}

/// What there was to report as the thread took it, as [`Pending`] has it.
struct Taken {
    news: Vec<(InstanceId, News)>,
    focused: Option<InstanceId>,
    waiting: Vec<SyncSender<()>>,
}

#[derive(Debug, Default)]
pub(crate) struct Reports {
    pending: Mutex<Pending>,
    ready: Condvar,
}

impl Reports {
    pub(crate) fn add(&self, instance: InstanceId, news: News) {
        self.update(|pending| pending.add(instance, news));
    }

    /// Has the runtime hear where the windows of `instances` are at this moment, before it returns.
    pub(crate) fn add_and_wait(&self, instances: &[InstanceId]) {
        let (told, all_told) = sync_channel(1);
        self.update(|pending| {
            for instance in instances {
                pending.add(instance.clone(), News::Changed);
            }
            pending.waiting.push(told);
        });
        // The thread that reports runs as long as the app, and answers each.
        all_told.recv().ok();
    }

    /// The window of `instance` is made again from now on, and does not count as closed as it goes.
    pub(crate) fn rebuild(&self, instance: InstanceId) {
        lock(&self.pending).rebuilding.insert(instance, false);
    }

    /// If the window of `instance` is being made again, notes that it is to close once it is.
    pub(crate) fn close_rebuilt(&self, instance: &InstanceId) -> bool {
        let mut pending = lock(&self.pending);
        let closes = pending.rebuilding.get_mut(instance);
        closes.is_some_and(|closes| {
            *closes = true;
            true
        })
    }

    /// The window of `instance` is made again, or cannot be. Whether it is to close now.
    pub(crate) fn rebuilt(&self, instance: &InstanceId) -> bool {
        let closes = lock(&self.pending).rebuilding.remove(instance);
        closes.unwrap_or(false)
    }

    /// Whether the window of `instance` is being made again.
    #[cfg(windows)]
    pub(crate) fn is_remade(&self, instance: &InstanceId) -> bool {
        lock(&self.pending).rebuilding.contains_key(instance)
    }

    /// Notes that a window of `instance` is gone.
    pub(crate) fn gone(&self, instance: InstanceId) {
        self.update(|pending| {
            if !pending.rebuilding.contains_key(&instance) {
                pending.add(instance, News::Closed);
            }
        });
    }

    /// Whether the window of `instance` has the keyboard.
    pub(crate) fn has_keyboard(&self, instance: &InstanceId) -> bool {
        lock(&self.pending).focused.as_ref() == Some(instance)
    }

    /// Notes that the window of `instance` gained or lost the keyboard. The one that had it has news too, as
    /// nothing tells of a page that changes places as it loses it.
    pub(crate) fn focus(&self, instance: InstanceId, focused: bool) {
        self.update(|pending| {
            let before = if focused {
                pending.focused.replace(instance.clone())
            } else {
                pending.focused.take_if(|had_it| *had_it == instance)
            };
            for changed in before.into_iter().chain([instance]) {
                pending.add(changed, News::Changed);
            }
        });
    }

    fn update(&self, change: impl FnOnce(&mut Pending)) {
        change(&mut lock(&self.pending));
        self.ready.notify_one();
    }

    /// Waits for news, and takes it all.
    fn take(&self) -> Taken {
        let wait = self
            .ready
            .wait_while(lock(&self.pending), |p| p.news.is_empty());
        let mut pending = wait.unwrap_or_else(PoisonError::into_inner);
        Taken {
            news: std::mem::take(&mut pending.news),
            focused: pending.focused.clone(),
            waiting: std::mem::take(&mut pending.waiting),
        }
    }

    /// Lets the changes of a [`FRAME`] gather, but keeps nobody waiting who asked for something.
    fn gather(&self) {
        let only_changes = |pending: &mut Pending| {
            let mut news = pending.news.iter();
            pending.waiting.is_empty() && news.all(|(_, news)| *news == News::Changed)
        };
        let pending = lock(&self.pending);
        // It fails only if a thread panicked, and what is there is to report all the same.
        drop(self.ready.wait_timeout_while(pending, FRAME, only_changes));
    }
}

impl Pending {
    fn add(&mut self, instance: InstanceId, news: News) {
        let entry = (instance, news);
        self.news.retain(|had| *had != entry);
        self.news.push(entry);
    }
}

/// Starts the thread that reports to the runtime `app` manages, for as long as the app runs.
pub(crate) fn start<R: Runtime>(app: AppHandle<R>) -> std::io::Result<()> {
    let reports = Arc::new(Reports::default());
    app.manage(Arc::clone(&reports));
    let reporting = move || {
        loop {
            let taken = reports.take();
            for (instance, news, events) in looked_at(&app, taken.news, taken.focused) {
                report(&app, &instance, &news, &events);
            }
            for told in taken.waiting {
                told.send(()).ok();
            }
            reports.gather();
        }
    };
    let thread = thread::Builder::new().name("qordia-reports".to_owned());
    thread.spawn(reporting).map(drop)
}

/// News of a window, and what of it goes to the runtime.
type Told = (InstanceId, News, Vec<HostEvent>);

/// `news`, with what the runtime is told of each. The main thread works it all out at once, as each look
/// at a window from another one waits for it. None once the desk is closing.
fn looked_at<R: Runtime>(
    app: &AppHandle<R>,
    news: Vec<(InstanceId, News)>,
    focused: Option<InstanceId>,
) -> Vec<Told> {
    let desk = app.clone();
    let looked = answered(|answer| {
        app.run_on_main_thread(move || {
            let look = |(instance, news)| {
                let has_focus = focused.as_ref() == Some(&instance);
                let events = events(&desk, &instance, &news, has_focus);
                (instance, news, events)
            };
            answer.send(news.into_iter().map(look).collect()).ok();
        })
    });
    looked.unwrap_or_default()
}

fn report<R: Runtime>(
    app: &AppHandle<R>,
    instance: &InstanceId,
    news: &News,
    events: &[HostEvent],
) {
    let Some(runtime) = desk(app) else {
        tracing::warn!(%instance, ?news, "no runtime to report a window to");
        return;
    };
    for event in events {
        if let Err(error) = runtime.on_host_event(event) {
            tracing::warn!(%error, ?event, "window report rejected");
        }
    }
    let closed = *news == News::Closed;
    // Nothing more goes to a page that failed, though one that hangs may go on.
    let lost = matches!(news, News::PageFailed(how) if *how != PageFailure::Hung);
    if closed || lost {
        pages::gone(app, instance);
    }
    if closed && let Some(brand) = app.try_state::<Brand>() {
        brand.pages.forget_stopped(instance);
    }
}

/// `news` as reports to the runtime. None for a window that has gone since, which has more news.
fn events<R: Runtime>(
    app: &AppHandle<R>,
    instance: &InstanceId,
    news: &News,
    focused: bool,
) -> Vec<HostEvent> {
    let window = seen(app, instance);
    let instance = instance.clone();
    match (news.clone(), window) {
        (News::Closed, _) => vec![HostEvent::Closed(instance)],
        (News::CloseRequested, _) => vec![HostEvent::CloseRequested(instance)],
        (News::OpenFailed(reason), _) => vec![HostEvent::OpenFailed { instance, reason }],
        (News::PageFailed(how), _) => vec![HostEvent::PageFailed { instance, how }],
        (News::Rebuilt, _) => vec![HostEvent::Rebuilt(instance)],
        (News::Answered(yes), _) => vec![HostEvent::Answered { instance, yes }],
        #[cfg(windows)]
        (News::Picked(what), _) => vec![HostEvent::Picked { instance, what }],
        #[cfg(windows)]
        (News::TabAsked(what), _) => vec![HostEvent::TabAsked { instance, what }],
        #[cfg(windows)]
        (News::NotTab, _) => vec![HostEvent::NotTab(instance)],
        #[cfg(windows)]
        (News::DragBegan, _) => vec![HostEvent::DragBegan(instance)],
        #[cfg(windows)]
        (News::DragEnded { with, end }, _) => {
            // Where each is, as it may have more news to come.
            let each = with.iter().filter_map(|id| Some((seen(app, id)?, id)));
            let mut events: Vec<HostEvent> = each.filter_map(|(w, id)| placed(&w, id)).collect();
            events.push(HostEvent::DragEnded { instance, end });
            events
        }
        (_, None) => Vec::new(),
        (News::Opened, Some(window)) => {
            let opened = |state| HostEvent::Opened { instance, state };
            place(&window, focused).map(opened).into_iter().collect()
        }
        (News::Changed, Some(window)) => {
            let placed = placed(&window, &instance);
            let focused = HostEvent::Focused { instance, focused };
            placed.into_iter().chain([focused]).collect()
        }
    }
}

/// Where `window`, of `instance`, is, unless it has just gone. If it is minimised, or a tab whose frame is
/// not there yet, it keeps the place it had.
fn placed<R: Runtime>(window: &WebviewWindow<R>, instance: &InstanceId) -> Option<HostEvent> {
    #[cfg(windows)]
    if crate::tabs::waits(window.app_handle(), instance) {
        return None;
    }
    let instance = instance.clone();
    if window.is_minimized().unwrap_or(true) {
        return Some(HostEvent::Minimised(instance));
    }
    let state = place(window, false)?;
    Some(HostEvent::Placed {
        instance,
        corner: state.corner,
        size: state.size,
        maximised: state.maximised,
        aside: state.aside,
        seen: state.seen,
    })
}

/// Where `window` is and whether it is maximised or full screen, unless it has just gone.
pub(crate) fn place<R: Runtime>(window: &WebviewWindow<R>, focused: bool) -> Option<WindowState> {
    let scale = window.scale_factor().ok()?;
    let position = window.outer_position().ok()?;
    let size = window.inner_size().ok()?.to_logical::<u32>(scale);
    let above = strip_page::height_in(window);
    let corner = Corner {
        x: position.x,
        y: position.y,
        dpi: dpi(scale),
    };
    let kind = page_of(window.label()).map_or(Kind::App, |(kind, _)| kind);
    Some(WindowState {
        corner,
        size: Size::nearest(kind, size.width, size.height.saturating_sub(above)),
        seen: visible_area(window, position).ok()?,
        minimised: false,
        maximised: window.is_maximized().unwrap_or(false)
            || window.is_fullscreen().unwrap_or(false),
        aside: is_aside(window),
        focused,
    })
}

/// `WindowState::aside`.
#[cfg(windows)]
fn is_aside<R: Runtime>(window: &WebviewWindow<R>) -> bool {
    let hwnd = crate::showing::hwnd_of(window);
    hwnd.is_some_and(|hwnd| {
        qordia_sys_windows::is_arranged(hwnd.ptr().addr()) || crate::snapping::is_cloaked(&hwnd)
    })
}

/// Only Windows tells.
#[cfg(not(windows))]
const fn is_aside<R: Runtime>(_: &WebviewWindow<R>) -> bool {
    false
}

/// What the user sees of `window`, whose top left corner is at `position`: on Windows less than all
/// of it, as an invisible border around it takes the pointer.
fn visible_area<R: Runtime>(
    window: &WebviewWindow<R>,
    position: PhysicalPosition<i32>,
) -> tauri::Result<Area> {
    #[cfg(windows)]
    if let Some(hwnd) = crate::showing::handle(window)?
        && let Some(area) = crate::snapping::visible_area(&hwnd)
    {
        return Ok(area);
    }
    Ok(area(position, window.outer_size()?))
}

#[cfg(test)]
mod tests;
