//! What the host reports about app windows. The event loop and the workers that build windows
//! only note which windows have news; one thread then has the main one look at them, and reports to the
//! runtime.
//! So reports come in order, a window dragged across the screen reports at most once a frame,
//! and the event loop never waits for the desktop agent.

use std::collections::BTreeMap;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use qordia_core::{InstanceId, lock};
#[cfg(windows)]
use qordia_windows::DragEnd;
use qordia_windows::{Area, Corner, HostError, HostEvent, Kind, PageFailure, Size, WindowState};
use tauri::{AppHandle, Manager, PhysicalPosition, Runtime, WebviewWindow};

use crate::brand::Brand;
use crate::environment::answered;
use crate::host::{area, dpi};
use crate::{desk, page_of, pages, window_of};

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
    /// The user picked a user channel in the window's system menu, or none.
    #[cfg(windows)]
    ChannelPicked(Option<String>),
}

#[derive(Debug, Default)]
struct Pending {
    /// News not yet reported, oldest first, and none of it twice: the last to come stays.
    news: Vec<(InstanceId, News)>,
    /// The window with the keyboard. Tauri's own `is_focused` is false while its webview has it.
    focused: Option<InstanceId>,
    /// The windows being made again, and whether each is to close once it is.
    rebuilding: BTreeMap<InstanceId, bool>,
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

    /// Notes that the window of `instance` gained or lost the keyboard.
    pub(crate) fn focus(&self, instance: InstanceId, focused: bool) {
        self.update(|pending| {
            if focused {
                pending.focused = Some(instance.clone());
            } else if pending.focused.as_ref() == Some(&instance) {
                pending.focused = None;
            }
            pending.add(instance, News::Changed);
        });
    }

    fn update(&self, change: impl FnOnce(&mut Pending)) {
        change(&mut lock(&self.pending));
        self.ready.notify_one();
    }

    /// Waits for news, and takes it all, with which window has the keyboard.
    fn take(&self) -> (Vec<(InstanceId, News)>, Option<InstanceId>) {
        let wait = self
            .ready
            .wait_while(lock(&self.pending), |p| p.news.is_empty());
        let mut pending = wait.unwrap_or_else(PoisonError::into_inner);
        (std::mem::take(&mut pending.news), pending.focused.clone())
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
            let (news, focused) = reports.take();
            for (instance, news, events) in looked_at(&app, news, focused) {
                report(&app, &instance, &news, &events);
            }
            thread::sleep(FRAME);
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
    let window = window_of(app, instance);
    let instance = instance.clone();
    match (news.clone(), window) {
        (News::Closed, _) => vec![HostEvent::Closed(instance)],
        (News::CloseRequested, _) => vec![HostEvent::CloseRequested(instance)],
        (News::OpenFailed(reason), _) => vec![HostEvent::OpenFailed { instance, reason }],
        (News::PageFailed(how), _) => vec![HostEvent::PageFailed { instance, how }],
        (News::Rebuilt, _) => vec![HostEvent::Rebuilt(instance)],
        (News::Answered(yes), _) => vec![HostEvent::Answered { instance, yes }],
        #[cfg(windows)]
        (News::ChannelPicked(channel), _) => vec![HostEvent::ChannelPicked { instance, channel }],
        #[cfg(windows)]
        (News::DragBegan, _) => vec![HostEvent::DragBegan(instance)],
        #[cfg(windows)]
        (News::DragEnded { with, end }, _) => {
            // Where each is, as it may have more news to come.
            let each = with.iter().filter_map(|id| Some((window_of(app, id)?, id)));
            let mut events: Vec<HostEvent> = each.flat_map(|(w, id)| placed(&w, id)).collect();
            events.push(HostEvent::DragEnded { instance, end });
            events
        }
        (_, None) => Vec::new(),
        (News::Opened, Some(window)) => {
            let opened = |state| HostEvent::Opened { instance, state };
            place(&window, focused).map(opened).into_iter().collect()
        }
        (News::Changed, Some(window)) => {
            let mut events = placed(&window, &instance);
            events.push(HostEvent::Focused { instance, focused });
            events
        }
    }
}

/// Where `window`, of `instance`, is. If it is minimised, it keeps the place it had.
fn placed<R: Runtime>(window: &WebviewWindow<R>, instance: &InstanceId) -> Vec<HostEvent> {
    let instance = instance.clone();
    if window.is_minimized().unwrap_or(true) {
        return vec![HostEvent::Minimised(instance)];
    }
    let Some(state) = place(window, false) else {
        return Vec::new();
    };
    let resized = HostEvent::Resized {
        instance: instance.clone(),
        size: state.size,
        maximised: state.maximised,
        seen: state.seen,
    };
    let moved = HostEvent::Moved {
        instance,
        corner: state.corner,
        seen: state.seen,
    };
    vec![resized, moved]
}

/// Where `window` is and whether it is maximised or full screen, unless it has just gone.
pub(crate) fn place<R: Runtime>(window: &WebviewWindow<R>, focused: bool) -> Option<WindowState> {
    let scale = window.scale_factor().ok()?;
    let position = window.outer_position().ok()?;
    let size = window.inner_size().ok()?.to_logical(scale);
    let corner = Corner {
        x: position.x,
        y: position.y,
        dpi: dpi(scale),
    };
    let kind = page_of(window.label()).map_or(Kind::App, |(kind, _)| kind);
    Some(WindowState {
        corner,
        size: Size::nearest(kind, size.width, size.height),
        seen: seen(window, position).ok()?,
        minimised: false,
        maximised: window.is_maximized().unwrap_or(false)
            || window.is_fullscreen().unwrap_or(false),
        focused,
    })
}

/// What the user sees of `window`, whose top left corner is at `position`: on Windows less than all
/// of it, as an invisible border around it takes the pointer.
fn seen<R: Runtime>(
    window: &WebviewWindow<R>,
    position: PhysicalPosition<i32>,
) -> tauri::Result<Area> {
    #[cfg(windows)]
    if let Some(hwnd) = crate::showing::handle(window)?
        && let Some(seen) = crate::snapping::seen(&hwnd)
    {
        return Ok(seen);
    }
    Ok(area(position, window.outer_size()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use qordia_core::fakes::SequentialIdGen;

    #[test]
    fn a_window_that_keeps_changing_is_looked_at_once() {
        let (reports, ids) = (Reports::default(), SequentialIdGen::new());
        let (a, b) = (InstanceId::generate(&ids), InstanceId::generate(&ids));
        for _ in 0..100 {
            reports.add(a.clone(), News::Changed);
        }
        reports.add(b.clone(), News::Opened);
        reports.add(a.clone(), News::Closed);
        let news = [
            (a.clone(), News::Changed),
            (b, News::Opened),
            (a, News::Closed),
        ];
        assert_eq!(reports.take().0, news);
    }

    #[cfg(windows)]
    #[test]
    fn a_window_goes_to_the_last_channel_picked() {
        let (reports, ids) = (Reports::default(), SequentialIdGen::new());
        let a = InstanceId::generate(&ids);
        let pick = |channel: Option<&str>| News::ChannelPicked(channel.map(str::to_owned));
        for channel in [Some("one"), None, Some("one")] {
            reports.add(a.clone(), pick(channel));
        }
        let news = [(a.clone(), pick(None)), (a, pick(Some("one")))];
        assert_eq!(reports.take().0, news);
    }

    #[test]
    fn a_window_made_again_does_not_count_as_closed() {
        let (reports, ids) = (Reports::default(), SequentialIdGen::new());
        let a = InstanceId::generate(&ids);
        assert!(!reports.close_rebuilt(&a), "it closes as any window does");
        reports.rebuild(a.clone());
        reports.gone(a.clone());
        assert!(!reports.rebuilt(&a));
        reports.add(a.clone(), News::Rebuilt);
        assert_eq!(reports.take().0, [(a.clone(), News::Rebuilt)]);
        reports.gone(a.clone());
        assert_eq!(reports.take().0, [(a.clone(), News::Closed)]);
        reports.rebuild(a.clone());
        assert!(reports.close_rebuilt(&a));
        assert!(reports.rebuilt(&a), "it was to close meanwhile");
    }

    #[test]
    fn the_keyboard_is_with_the_window_that_gained_it_last() {
        let (reports, ids) = (Reports::default(), SequentialIdGen::new());
        let (a, b) = (InstanceId::generate(&ids), InstanceId::generate(&ids));
        reports.focus(a.clone(), true);
        reports.focus(b.clone(), true);
        reports.focus(a, false);
        assert_eq!(reports.take().1, Some(b.clone()));
        reports.focus(b, false);
        assert_eq!(reports.take().1, None);
    }
}
