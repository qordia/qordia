//! What the user drags, and what goes with it.

use core::cell::RefCell;
use core::time::Duration;
use std::sync::Arc;
use std::time::Instant;

use qordia_core::{InstanceId, lock};
use qordia_sys_windows::{Drag, Edge, Rect, drags_outline, is_arranged, on_drag};
use qordia_windows::{Area, DragEnd, Held, Piece, Side, WindowState};
use tauri::{AppHandle, Manager, Runtime, WebviewWindow, Window};
use winsafe::{DwmAttr, GetAsyncKeyState, HWND, co};

use super::placing::{Border, put, visible_area};
use super::{Shown, Together, all_shown, arrangement};
use crate::reports::{News, Reports, place};
use crate::screen::monitors;
use crate::seen::{seen, shows_apps};
use crate::showing::{hwnd_of, made_handle};
use crate::tabs::known_as;

/// The windows that the user has hold of. However that ends, the runtime hears of it as this drops.
struct Dragged<R: Runtime> {
    app: AppHandle<R>,
    held: Held,
    /// Those of `held`, in its order.
    windows: Vec<(InstanceId, HWND)>,
    /// The windows of apps that it may join, or is with, and itself.
    shown: Vec<InstanceId>,
    /// The one of `windows` that `held` has its scale from.
    scaled: InstanceId,
    /// Whether they drag with the mouse. With the keyboard, Ctrl moves a window by less.
    with_mouse: bool,
    /// Whether the system moves the first window only as they let go. Then the others wait too.
    outline: bool,
    /// Where the windows went last, and whether the first one alone, once the user has moved it.
    last: Option<(Vec<Area>, bool)>,
    end: DragEnd,
    /// How many times it moved, and what the longest of those took.
    steps: (u32, Duration),
}

/// Has `window`, if it shows the pages of apps, meet others and take its group along as the user drags it.
pub(crate) fn window_ready<R: Runtime>(window: &Window<R>) {
    let label = window.label().to_owned();
    if !shows_apps(&label) {
        return;
    }
    let Some(hwnd) = made_handle(window) else {
        return;
    };
    let app = window.app_handle().clone();
    let dragged = RefCell::new(None);
    let its = label.clone();
    let heard = move |what: Drag<'_>| {
        // Out of it meanwhile, as moving windows has the system tell them.
        let mut had: Option<Dragged<R>> = dragged.take();
        match (what, &mut had) {
            (Drag::Began, _) => {
                had = known_as(&app, &its).and_then(|instance| Dragged::begin(&app, &instance));
            }
            (Drag::Moving(to), Some(had)) => had.step(to, None),
            (Drag::Sizing { across, down, to }, Some(had)) => had.step(to, Some([across, down])),
            (Drag::Ended, Some(ending)) => {
                ending.let_go();
                had = None;
            }
            (_, None) => {}
        }
        dragged.replace(had);
    };
    if let Err(error) = on_drag(hwnd.ptr().addr(), heard) {
        tracing::warn!(label, %error, "a window meets no other as the user drags it");
    }
}

impl<R: Runtime> Dragged<R> {
    /// The user took hold of the window of `instance`. `None` if windows do not meet.
    fn begin(app: &AppHandle<R>, instance: &InstanceId) -> Option<Self> {
        let distance = lock(&app.state::<Together>().how).as_ref()?.distance;
        let window = seen(app, instance)?;
        let (hwnd, state) = shown(&window)?;
        let arrangement = arrangement(app);
        // One that is maximised, or that the system snapped, gets its own size back, and is not where
        // its group is.
        let is_away = state.is_away() || state.aside;
        let group: Vec<&InstanceId> = if is_away {
            Vec::new()
        } else {
            arrangement.others(instance).collect()
        };
        let mut windows = vec![(instance.clone(), hwnd)];
        let mut pieces = vec![piece(&window, &state)];
        let (mut others, mut seen) = (Vec::new(), vec![instance.clone()]);
        let scaled = arrangement.scaled_by(instance);
        let mut scaled_at = (instance.clone(), state.corner.dpi);
        for other in all_shown(app).filter(|other| other.instance != *instance) {
            let is_of_group = group.contains(&&other.instance);
            if is_of_group || other.may_join() {
                seen.push(other.instance.clone());
            }
            let Shown {
                instance: id,
                window,
                hwnd,
                state,
            } = other;
            if !is_of_group {
                others.push(state.seen);
                continue;
            }
            if id == *scaled {
                scaled_at = (id.clone(), state.corner.dpi);
            }
            pieces.push(piece(&window, &state));
            windows.push((id, hwnd));
        }
        let (scaled, scale) = scaled_at;
        let monitors = monitors(app).unwrap_or_default();
        let held = Held {
            windows: pieces,
            dpi: state.corner.dpi,
            scale,
            others,
            work: monitors.iter().map(|monitor| monitor.work).collect(),
            distance,
        };
        app.state::<Arc<Reports>>()
            .add(instance.clone(), News::DragBegan);
        Some(Self {
            app: app.clone(),
            held,
            windows,
            shown: seen,
            scaled,
            // Whichever of its buttons is the first one.
            with_mouse: GetAsyncKeyState(co::VK::LBUTTON) || GetAsyncKeyState(co::VK::RBUTTON),
            outline: drags_outline(),
            last: None,
            end: DragEnd::Nothing,
            steps: (0, Duration::ZERO),
        })
    }

    /// The system is about to put the first window at `to`, as the user drags it, or those of its edges
    /// that `edges` names. Changes that, and moves the others.
    fn step(&mut self, to: &mut Rect, edges: Option<[Option<Edge>; 2]>) {
        let began = Instant::now();
        let Some((_, first)) = self.windows.first() else {
            return;
        };
        let Some(border) = Border::of(first) else {
            return;
        };
        let (wish, dpi) = (border.within(*to), first.GetDpiForWindow());
        let freed = self.with_mouse && GetAsyncKeyState(co::VK::CONTROL);
        let areas = match edges {
            _ if freed => self.held.alone(wish),
            None => self.held.moved(wish, dpi),
            Some(edges) => {
                let sides = edges.into_iter().flatten().map(side);
                self.held.resized(wish, sides, dpi)
            }
        };
        if self.windows.len() > 1 && !self.outline {
            // The first one too, so that no picture of the screen has it behind the others.
            put(self.places(&areas));
        }
        // Its border is another one on a monitor of another scale.
        if let (Some(border), Some(area)) = (Border::of(first), areas.first()) {
            *to = border.around(*area);
        }
        self.last = Some((areas, freed));
        let (count, longest) = self.steps;
        self.steps = (count.saturating_add(1), longest.max(began.elapsed()));
    }

    fn places(&self, areas: &[Area]) -> impl Iterator<Item = (&HWND, Area)> {
        let handles = self.windows.iter().map(|(_, hwnd)| hwnd);
        handles.zip(areas.iter().copied())
    }

    /// The user let go, or took back what they did with Escape. If the system snapped or maximised the
    /// window for that, it is where the system wants it, and the others are where they were.
    fn let_go(&mut self) {
        let (Some((areas, freed)), Some((instance, first))) = (&self.last, self.windows.first())
        else {
            return;
        };
        let (steps, longest) = self.steps;
        tracing::debug!(
            windows = self.windows.len(),
            steps,
            longest_ms = longest.as_secs_f64() * 1000.0,
            "a drag ended"
        );
        let (were, now) = (self.held.areas(), visible_area(first));
        if first.IsZoomed() || is_arranged(first.ptr().addr()) {
            return put(self.places(&were).skip(1));
        }
        if now.as_ref() == were.first() && now.as_ref() != areas.first() {
            return put(self.places(&were));
        }
        put(self.places(areas));
        self.end = if *freed {
            DragEnd::Freed
        } else {
            let is_as_before = first.GetDpiForWindow() == self.held.dpi;
            let scaled = if is_as_before { &self.scaled } else { instance };
            DragEnd::LetGo {
                shown: self.shown.clone(),
                scaled: scaled.clone(),
            }
        };
    }
}

impl<R: Runtime> Drop for Dragged<R> {
    fn drop(&mut self) {
        let with: Vec<InstanceId> = self.windows.drain(..).map(|(id, _)| id).collect();
        let Some(instance) = with.first().cloned() else {
            return;
        };
        let end = core::mem::replace(&mut self.end, DragEnd::Nothing);
        let reports = self.app.state::<Arc<Reports>>();
        reports.add(instance, News::DragEnded { with, end });
    }
}

/// `window`, which is as `state` says, as one of a group.
fn piece<R: Runtime>(window: &WebviewWindow<R>, state: &WindowState) -> Piece {
    state.piece(!window.is_resizable().unwrap_or(true))
}

const fn side(edge: Edge) -> Side {
    match edge {
        Edge::Left => Side::Left,
        Edge::Top => Side::Top,
        Edge::Right => Side::Right,
        Edge::Bottom => Side::Bottom,
    }
}

/// `window` and where it is, if the user can see it: not one that is hidden, minimised, or on another
/// virtual desktop.
pub(super) fn shown<R: Runtime>(window: &WebviewWindow<R>) -> Option<(HWND, WindowState)> {
    let hwnd = hwnd_of(window)?;
    if !hwnd.IsWindowVisible() || hwnd.IsIconic() || is_cloaked(&hwnd) {
        return None;
    }
    Some((hwnd, place(window, false)?))
}

/// Whether the system shows the window of `hwnd` nowhere, though it is open, as on another virtual desktop.
pub(crate) fn is_cloaked(hwnd: &HWND) -> bool {
    let why = hwnd.DwmGetWindowAttribute(co::DWMWA::CLOAKED);
    matches!(why, Ok(DwmAttr::Cloaked(why)) if why.raw() != 0)
}
