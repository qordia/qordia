//! The window registry: which app each instance belongs to, and where it is in its
//! lifecycle and on the desktop. A pure state machine driven by [`HostEvent`]s.

mod groups;

use std::collections::BTreeMap;

use qordia_core::{AppId, IdGen, InstanceId, Limit};
use qordia_types::windows_v1::WindowEventType;

use crate::WindowError;
use crate::arrangement::Arrangement;
use crate::event::{HostEvent, WindowState};
use crate::geometry::{Corner, Size};

/// Where an app window is in its life. A closed window leaves the registry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lifecycle {
    /// Reserved and requested from the host, not yet confirmed.
    Opening,
    /// The host confirmed the window exists, and last reported it so.
    Open(WindowState),
}

/// An open window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Window {
    /// The app instance it shows.
    pub instance: InstanceId,
    /// The instance's app.
    pub app: AppId,
    /// Where it is.
    pub state: WindowState,
    /// Its own place: where it is, or goes back to from being maximised.
    pub own: (Corner, Size),
}

/// What a host event did to the registry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// A window opened.
    Opened(Window),
    /// This happened to an open window, all at once.
    Changed(Vec<WindowEventType>, Window),
    /// An open window closed. This is how it was last.
    Closed(Window),
    /// An opening window failed, or closed before it opened. Its slot is free again.
    Failed(InstanceId),
    /// Nothing: the instance is not in the registry, for example a repeated `Closed`, or the
    /// window was already so.
    Ignored,
}

#[derive(Debug)]
struct Entry {
    app: AppId,
    state: Lifecycle,
    /// Its own place, once it is known.
    own: Option<(Corner, Size)>,
    /// Whether it is to close, once it is open.
    closing: bool,
    /// Whether its app, or another, hid it.
    hidden: bool,
    /// When it was reserved, counted in reservations.
    reserved: u64,
}

impl Entry {
    /// The window, open in `state`.
    fn window(&self, instance: &InstanceId, state: WindowState) -> Window {
        Window {
            instance: instance.clone(),
            app: self.app.clone(),
            state,
            own: self.own.unwrap_or((state.corner, state.size)),
        }
    }
}

/// Every app window the platform knows about, with caps from [`Limit::WindowsPerApp`] and
/// [`Limit::Windows`].
#[derive(Debug, Default)]
pub struct WindowRegistry {
    windows: BTreeMap<InstanceId, Entry>,
    /// Which of them are snapped together.
    arrangement: Arrangement,
    /// The reservations made.
    reservations: u64,
}

impl WindowRegistry {
    /// An empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Reserves a new instance of `app`, opening until the host reports on it.
    ///
    /// # Errors
    ///
    /// [`WindowError::Core`] when `app` or the platform has no window slot left, and
    /// [`WindowError::DuplicateInstance`] when `ids` repeats an id still in use.
    pub fn reserve(&mut self, app: &AppId, ids: &dyn IdGen) -> Result<InstanceId, WindowError> {
        let instance = InstanceId::generate(ids);
        self.reserve_as(app, instance.clone())?;
        Ok(instance)
    }

    /// Reserves `instance`, an id chosen elsewhere, as a new instance of `app`, opening until
    /// the host reports on it.
    ///
    /// # Errors
    ///
    /// [`WindowError::Core`] when `app` or the platform has no window slot left, and
    /// [`WindowError::DuplicateInstance`] when `instance` is still in use.
    pub fn reserve_as(&mut self, app: &AppId, instance: InstanceId) -> Result<(), WindowError> {
        let of_app = self.windows.values().filter(|e| e.app == *app).count();
        Limit::WindowsPerApp.check(of_app + 1)?;
        Limit::Windows.check(self.windows.len() + 1)?;
        if self.windows.contains_key(&instance) {
            return Err(WindowError::DuplicateInstance(instance));
        }
        self.reservations = self.reservations.saturating_add(1);
        let entry = Entry {
            app: app.clone(),
            state: Lifecycle::Opening,
            own: None,
            closing: false,
            hidden: false,
            reserved: self.reservations,
        };
        self.windows.insert(instance, entry);
        debug_assert!(self.windows.len() <= Limit::Windows.max());
        Ok(())
    }

    /// The app of `instance`, whether its window is opening or open.
    #[must_use]
    pub fn app_of(&self, instance: &InstanceId) -> Option<&AppId> {
        self.windows.get(instance).map(|entry| &entry.app)
    }

    /// Every instance, opening or open, with its app.
    pub fn instances(&self) -> impl Iterator<Item = (&InstanceId, &AppId)> {
        self.windows.iter().map(|(id, entry)| (id, &entry.app))
    }

    /// The place of `instance` among its app's windows, opening or open, in the order they were
    /// reserved: 1 for the oldest.
    #[must_use]
    pub fn place(&self, instance: &InstanceId) -> Option<usize> {
        let entry = self.windows.get(instance)?;
        let older = (self.windows.values())
            .filter(|other| other.app == entry.app && other.reserved < entry.reserved);
        Some(older.count() + 1)
    }

    /// Marks every window as closing, and returns their instances.
    pub fn close_all(&mut self) -> Vec<InstanceId> {
        let all = self.windows.iter_mut().map(|(instance, entry)| {
            entry.closing = true;
            instance.clone()
        });
        all.collect()
    }

    /// Marks the window of `instance`, if it is in the registry, as closing.
    pub fn close(&mut self, instance: &InstanceId) {
        if let Some(entry) = self.windows.get_mut(instance) {
            entry.closing = true;
        }
    }

    /// Whether the window of `instance` is to close.
    #[must_use]
    pub fn closes(&self, instance: &InstanceId) -> bool {
        self.windows.get(instance).is_some_and(|e| e.closing)
    }

    /// Whether any window is to close.
    #[must_use]
    pub fn is_closing(&self) -> bool {
        self.windows.values().any(|entry| entry.closing)
    }

    /// Whether every window is open, and none is to close.
    #[must_use]
    pub fn is_settled(&self) -> bool {
        let open = |entry: &Entry| entry.state != Lifecycle::Opening && !entry.closing;
        self.windows.values().all(open)
    }

    /// Every open window, in the order they were reserved, as [`WindowRegistry::place`] counts them.
    pub fn open_windows(&self) -> impl Iterator<Item = Window> {
        let mut all: Vec<_> = self.windows.iter().collect();
        all.sort_unstable_by_key(|(_, entry)| entry.reserved);
        all.into_iter()
            .filter_map(|(instance, _)| self.window(instance).ok())
    }

    /// The open window of `instance`.
    ///
    /// # Errors
    ///
    /// [`WindowError::UnknownInstance`] when it is not in the registry, and
    /// [`WindowError::StillOpening`] before the host has reported it open.
    pub fn window(&self, instance: &InstanceId) -> Result<Window, WindowError> {
        match self.windows.get(instance) {
            None => Err(WindowError::UnknownInstance(instance.clone())),
            Some(entry) => match entry.state {
                Lifecycle::Opening => Err(WindowError::StillOpening(instance.clone())),
                Lifecycle::Open(state) => Ok(entry.window(instance, state)),
            },
        }
    }

    /// Notes that the window of `instance` is to open at `own`, its own place even if it opens
    /// maximised: the host tells only where it is then.
    pub fn opens_at(&mut self, instance: &InstanceId, own: (Corner, Size)) {
        if let Some(entry) = self.windows.get_mut(instance) {
            entry.own = Some(own);
        }
    }

    /// Frees the slot of an opening instance whose request the host refused, so no report
    /// will ever come for it.
    ///
    /// # Errors
    ///
    /// [`WindowError::UnknownInstance`] when it is not in the registry, and
    /// [`WindowError::IllegalTransition`] when it is already open.
    pub fn release(&mut self, instance: &InstanceId) -> Result<(), WindowError> {
        match self.window(instance) {
            Ok(_) => Err(WindowError::IllegalTransition(instance.clone())),
            Err(WindowError::StillOpening(_)) => {
                self.remove(instance);
                Ok(())
            }
            Err(unknown) => Err(unknown),
        }
    }

    /// Applies what the host reported. Every event is handled in every state: events that
    /// change nothing apps hear of are [`Change::Ignored`], and impossible ones are errors that leave
    /// the registry unchanged. Until a window has opened, only whether it does matters: the report
    /// that it has says where.
    ///
    /// # Errors
    ///
    /// [`WindowError::IllegalTransition`] for `Opened` or `OpenFailed` on an open window.
    pub fn apply(&mut self, event: &HostEvent) -> Result<Change, WindowError> {
        let instance = event.instance();
        let Some(entry) = self.windows.get_mut(instance) else {
            return Ok(Change::Ignored);
        };
        let (was, state) = match (entry.state, event) {
            (Lifecycle::Opening, HostEvent::Opened { state, .. }) => (None, *state),
            (Lifecycle::Opening, HostEvent::OpenFailed { .. } | HostEvent::Closed(_)) => {
                self.remove(instance);
                return Ok(Change::Failed(instance.clone()));
            }
            (Lifecycle::Opening, _) => return Ok(Change::Ignored),
            (Lifecycle::Open(_), HostEvent::Opened { .. } | HostEvent::OpenFailed { .. }) => {
                return Err(WindowError::IllegalTransition(instance.clone()));
            }
            (Lifecycle::Open(state), HostEvent::Closed(_)) => {
                let window = entry.window(instance, state);
                self.remove(instance);
                return Ok(Change::Closed(window));
            }
            (Lifecycle::Open(state), _) => {
                // Whoever owns a window decides what the user closing it means, and what to do about its
                // page, its channel and its frame.
                let Some(next) = after(state, event) else {
                    return Ok(Change::Ignored);
                };
                (Some(state), next)
            }
        };
        entry.state = Lifecycle::Open(state);
        if !state.is_away() {
            entry.own = Some((state.corner, state.size));
        }
        let what = was.map(|was| changes(&was, &state));
        if what.as_ref().is_some_and(Vec::is_empty) {
            return Ok(Change::Ignored);
        }
        let window = entry.window(instance, state);
        Ok(match what {
            Some(what) => Change::Changed(what, window),
            None => Change::Opened(window),
        })
    }

    /// The window of `instance` is gone, or never opened.
    fn remove(&mut self, instance: &InstanceId) {
        self.windows.remove(instance);
        self.arrangement.remove(instance);
    }

    /// Number of windows, opening or open.
    #[must_use]
    pub fn len(&self) -> usize {
        self.windows.len()
    }

    /// Whether no window is opening or open.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.windows.is_empty()
    }
}

/// How `event` leaves an open window in `state`. `None` for one that does not change an open window's
/// state.
const fn after(state: WindowState, event: &HostEvent) -> Option<WindowState> {
    Some(match *event {
        HostEvent::Minimised(_) => WindowState {
            minimised: true,
            ..state
        },
        HostEvent::Placed {
            corner,
            size,
            maximised,
            aside,
            seen,
            ..
        } => WindowState {
            corner,
            size,
            seen,
            minimised: false,
            maximised,
            aside,
            focused: state.focused,
        },
        HostEvent::Focused { focused, .. } => WindowState { focused, ..state },
        HostEvent::Opened { .. }
        | HostEvent::OpenFailed { .. }
        | HostEvent::Closed(_)
        | HostEvent::CloseRequested(_)
        | HostEvent::PageFailed { .. }
        | HostEvent::Titled { .. }
        | HostEvent::Rebuilt(_)
        | HostEvent::Answered { .. }
        | HostEvent::Picked { .. }
        | HostEvent::DragBegan(_)
        | HostEvent::DragEnded { .. }
        | HostEvent::TabAsked { .. }
        | HostEvent::NotTab(_) => return None,
    })
}

/// What apps hear of a window that `was` so and is so `now`. They do not hear of what the user sees of
/// it.
fn changes(was: &WindowState, now: &WindowState) -> Vec<WindowEventType> {
    let keyboard = if now.focused {
        WindowEventType::WindowFocused
    } else {
        WindowEventType::WindowBlurred
    };
    let all = [
        (was.size != now.size, WindowEventType::WindowResized),
        (was.corner != now.corner, WindowEventType::WindowMoved),
        (
            was.for_apps() != now.for_apps(),
            WindowEventType::WindowStateChanged,
        ),
        (was.focused != now.focused, keyboard),
    ];
    let changed = all.into_iter().filter(|(changed, _)| *changed);
    changed.map(|(_, what)| what).collect()
}

#[cfg(test)]
mod tests;
