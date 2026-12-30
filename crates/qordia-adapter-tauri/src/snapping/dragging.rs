//! What the user drags, and what goes with it.

use core::cell::RefCell;
use core::time::Duration;
use std::sync::Arc;
use std::time::Instant;

use qordia_core::{InstanceId, lock};
use qordia_sys_windows::{Drag, Edge, Rect, drags_outline, is_arranged, on_drag};
use qordia_windows::{Area, Corner, DragEnd, Held, Side, Spot};
use tauri::{AppHandle, Manager, Runtime, WebviewWindow, Window};
use winsafe::{DwmAttr, GetAsyncKeyState, GetCursorPos, HWND, HwndPlace, co};

use super::dropping::{Target, targets, under_pointer};
use super::group::Group;
use super::placing::{Border, put, visible_area};
use super::{Shown, Together, all_visible, arrangement, stack};
use crate::reports::{News, Reports};
use crate::screen::{dpi, monitors, physical};
use crate::seen::shows_apps;
use crate::showing::{hwnd_of, made_handle};
use crate::tabs;

/// The windows that the user has hold of. However that ends, the runtime hears of it as this drops.
struct Dragged<R: Runtime> {
    app: AppHandle<R>,
    held: Held,
    /// Those of `held`, in its order.
    windows: Vec<(InstanceId, HWND)>,
    /// The windows of apps that it may join, or is with, and itself.
    shown: Vec<InstanceId>,
    /// The windows that it may become a tab of.
    targets: Vec<Target<R>>,
    /// Which of those it would, and at which place among its tabs, if they let go now.
    over: Option<(usize, Option<usize>)>,
    /// The one of those whose bar they took hold over, until the pointer has left that.
    from: Option<usize>,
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
                had =
                    tabs::known_as(&app, &its).and_then(|instance| Dragged::begin(&app, &instance));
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
    /// The user took hold of the window of `instance`. `None` if windows neither meet nor share frames.
    fn begin(app: &AppHandle<R>, instance: &InstanceId) -> Option<Self> {
        let together = app.state::<Together>();
        let was_tab = lock(&together.out).take().as_ref() == Some(instance);
        let distance = lock(&together.how).as_ref().map(|how| how.distance);
        if distance.is_none() && !tabs::are_on(app) {
            return None;
        }
        let (first, others): (Vec<Shown<R>>, Vec<Shown<R>>) =
            all_visible(app).partition(|shown| shown.instance == *instance);
        let first = first.into_iter().next()?;
        let targets = targets(app, &first, &others);
        // A tab came to where the pointer is.
        let from = (!was_tab).then(|| under_pointer(app, &targets, &first.hwnd));
        let dpi = first.state.corner.dpi;
        let group = Group::of(first, others, &arrangement(app));
        let (scaled, scale) = group.scaled;
        let monitors = monitors(app).unwrap_or_default();
        let held = Held {
            windows: group.pieces,
            dpi,
            scale,
            others: group.others,
            work: monitors.iter().map(|monitor| monitor.work).collect(),
            distance: distance.unwrap_or(0),
        };
        app.state::<Arc<Reports>>()
            .add(instance.clone(), News::DragBegan);
        Some(Self {
            app: app.clone(),
            held,
            windows: group.windows,
            shown: group.shown,
            targets,
            over: None,
            from: from.flatten().map(|(at, _)| at),
            scaled,
            with_mouse: is_button_down(),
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
        let freed = self.with_mouse && GetAsyncKeyState(co::VK::CONTROL);
        let may_drop = self.with_mouse && edges.is_none() && self.held.may_drop(freed);
        let over = if may_drop { self.aimed_at() } else { None };
        let Some((_, first)) = self.windows.first() else {
            return;
        };
        let Some(border) = Border::of(first) else {
            return;
        };
        let (wish, dpi) = (border.within(*to), first.GetDpiForWindow());
        let areas = match edges {
            _ if freed || over.is_some() => self.held.alone(wish),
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
        self.aim(over);
        let (count, longest) = self.steps;
        self.steps = (count.saturating_add(1), longest.max(began.elapsed()));
    }

    /// The window whose bar the pointer is on, and the place there. Not the one that theirs covered as they took
    /// hold of it, until the pointer has left that: they may only want theirs a little aside.
    fn aimed_at(&mut self) -> Option<(usize, Option<usize>)> {
        let (_, first) = self.windows.first()?;
        let over = under_pointer(&self.app, &self.targets, first);
        if over.map(|(at, _)| at) != self.from {
            self.from = None;
        }
        over.filter(|_| self.from.is_none())
    }

    /// Marks the window that they would drop theirs on now, and has theirs go behind it, where it does not
    /// cover the mark. The one before that has it no longer.
    fn aim(&mut self, over: Option<(usize, Option<usize>)>) {
        let before = core::mem::replace(&mut self.over, over);
        if before == over {
            return;
        }
        let (left, at) = (before.map(|(at, _)| at), over.map(|(at, _)| at));
        let target = |at: Option<usize>| self.targets.get(at?);
        if left != at
            && let Some((_, first)) = self.windows.first()
        {
            if let Some(left) = target(left) {
                left.unmark(&self.app);
            }
            let front = target(at).and_then(|now| {
                now.mark();
                hwnd_of(&now.window)
            });
            let top = HwndPlace::Place(co::HWND_PLACE::TOP);
            stack(first, front.map_or(top, HwndPlace::Hwnd));
        }
        if let Some(now) = target(at) {
            now.aim(&self.app, over.and_then(|(_, place)| place));
        }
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
        let is_back = now.as_ref() == were.first() && now.as_ref() != areas.first();
        // Whatever the system does with a window at that edge of the screen.
        if let Some((target, index)) = self.over.take_if(|_| !is_back)
            && let Some(target) = self.targets.get(target)
        {
            // It stays behind that one until it is a tab there.
            target.unmark(&self.app);
            self.end = DragEnd::Onto {
                window: target.instance.clone(),
                index,
            };
            return;
        }
        if first.IsZoomed() || is_arranged(first.ptr().addr()) {
            return put(self.places(&were).skip(1));
        }
        if is_back {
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
        self.aim(None);
        let with: Vec<InstanceId> = self.windows.drain(..).map(|(id, _)| id).collect();
        let Some(instance) = with.first().cloned() else {
            return;
        };
        let end = core::mem::replace(&mut self.end, DragEnd::Nothing);
        let reports = self.app.state::<Arc<Reports>>();
        reports.add(instance, News::DragEnded { with, end });
    }
}

/// Where the pointer has hold of the title bar of a window that comes to it, from the left end of that and
/// from its top, in logical pixels.
const GRIP: (u32, u32) = (120, 16);

/// Where `window` goes for the pointer to have hold of its title bar. None if there is no pointer, as when the
/// session has just been locked.
pub(crate) fn in_hand<R: Runtime>(window: &WebviewWindow<R>) -> Option<Spot> {
    let at = GetCursorPos().ok()?;
    let (width, scale) = (window.outer_size().ok()?.width, window.scale_factor().ok()?);
    let middle = i32::try_from(width / 2).unwrap_or(i32::MAX);
    Some(Spot::Corner(Corner {
        x: at.x.saturating_sub(physical(GRIP.0, scale).min(middle)),
        y: at.y.saturating_sub(physical(GRIP.1, scale)),
        dpi: dpi(scale),
    }))
}

/// Has the user drag `window`, of `instance`, which was a tab until now, if they still hold the button of the
/// mouse down.
pub(crate) fn go_on<R: Runtime>(
    window: &WebviewWindow<R>,
    instance: &InstanceId,
) -> tauri::Result<()> {
    if !is_button_down() {
        return Ok(());
    }
    *lock(&window.state::<Together>().out) = Some(instance.clone());
    window.start_dragging()
}

/// Whether the user holds a button of the mouse down, whichever of them is the first one.
fn is_button_down() -> bool {
    GetAsyncKeyState(co::VK::LBUTTON) || GetAsyncKeyState(co::VK::RBUTTON)
}

const fn side(edge: Edge) -> Side {
    match edge {
        Edge::Left => Side::Left,
        Edge::Top => Side::Top,
        Edge::Right => Side::Right,
        Edge::Bottom => Side::Bottom,
    }
}

/// Whether the user can see the window of `hwnd`, unless others cover it: not one that is hidden, minimised, or
/// on another virtual desktop.
pub(super) fn is_in_sight(hwnd: &HWND) -> bool {
    hwnd.IsWindowVisible() && !hwnd.IsIconic() && !is_cloaked(hwnd)
}

/// Whether the system shows the window of `hwnd` nowhere, though it is open, as on another virtual desktop.
pub(crate) fn is_cloaked(hwnd: &HWND) -> bool {
    let why = hwnd.DwmGetWindowAttribute(co::DWMWA::CLOAKED);
    matches!(why, Ok(DwmAttr::Cloaked(why)) if why.raw() != 0)
}
