//! What the fake window host is asked for, and what a window system reports of it.

use std::collections::BTreeMap;
use std::mem;

use qordia_core::InstanceId;

use crate::arrangement::{Arrangement, Tabs};
use crate::edge::Strip;
use crate::event::{HostEvent, WindowState};
use crate::geometry::{Corner, Position, Size};
use crate::host::{Spot, TitleButton};
use crate::monitor::Area;
use crate::spec::{Keyboard, Kind, WindowSpec};
use crate::tabbing::Out;
use crate::text::{Question, StoppedText};

/// Where a window opens that has no spot of its own.
const TOP_LEFT: Spot = Spot::Position(Position { x: 0, y: 0 });

/// A request the fake host received.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    /// `WindowHost::open`.
    Open(Box<WindowSpec>),
    /// `WindowHost::close`.
    Close(InstanceId),
    /// `WindowHost::move_to`.
    Move(InstanceId, Spot),
    /// `WindowHost::resize`.
    Resize(InstanceId, Size),
    /// `WindowHost::focus`.
    Focus(InstanceId),
    /// `WindowHost::press`.
    Press(InstanceId, TitleButton),
    /// `WindowHost::show`.
    Show(InstanceId, bool),
    /// `WindowHost::reload`.
    Reload(InstanceId),
    /// `WindowHost::rebuild`.
    Rebuild(Box<WindowSpec>, Option<StoppedText>),
    /// `WindowHost::ask`.
    Ask(InstanceId, Question),
    /// `WindowHost::retitle`.
    Retitle(InstanceId, String),
    /// `WindowHost::reserve`.
    Reserve(InstanceId, Option<Strip>),
    /// `WindowHost::lay_out`.
    LayOut(Vec<(InstanceId, Area)>),
    /// `WindowHost::arrange`, with other frames than before.
    Share(Vec<Tabs>, Option<(InstanceId, Out)>),
    /// `WindowHost::show_apps`.
    ShowApps(bool),
    /// `WindowHost::show_sign_in`.
    ShowSignIn(bool),
    /// `WindowHost::raise_sign_in`.
    RaiseSignIn,
    /// `WindowHost::quit`.
    Quit,
}

/// A window that the fake host was asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Shown {
    /// Its own place: where it is, or goes back to from being maximised.
    own: (Corner, Size),
    minimised: bool,
    maximised: bool,
}

impl Default for Shown {
    fn default() -> Self {
        Self {
            own: (corner(TOP_LEFT), Size::DEFAULT),
            minimised: false,
            maximised: false,
        }
    }
}

impl Shown {
    /// Where it is, or comes back to from being minimised.
    fn place(&self) -> (Corner, Size) {
        if self.maximised {
            maximised()
        } else {
            self.own
        }
    }

    /// What the host reports of it, the window of `instance`.
    fn report(&self, instance: &InstanceId) -> HostEvent {
        let instance = instance.clone();
        if self.minimised {
            return HostEvent::Minimised(instance);
        }
        let (corner, size) = self.place();
        HostEvent::Placed {
            instance,
            corner,
            size,
            maximised: self.maximised,
            aside: false,
            seen: Area::of(corner, size),
        }
    }
}

/// The windows that the fake host was asked for, as a window system would have them.
#[derive(Debug, Default)]
pub(super) struct Desktop {
    windows: BTreeMap<InstanceId, Shown>,
    /// The one with the keyboard.
    focused: Option<InstanceId>,
}

impl Desktop {
    /// What a window system reports once it has done what `request` asks of windows, those of
    /// `arrangement` together. One that opens without a spot goes to the top left.
    pub(super) fn reports(
        &mut self,
        request: &Request,
        arrangement: &Arrangement,
    ) -> Vec<HostEvent> {
        let mut events = self.does(request, arrangement);
        let placed = |event: &HostEvent| match event {
            HostEvent::Placed { instance, .. } | HostEvent::Minimised(instance) => {
                Some(instance.clone())
            }
            _ => None,
        };
        let placed: Vec<InstanceId> = events.iter().filter_map(placed).collect();
        for instance in placed {
            events.extend(self.share(arrangement.sharing(&instance), &instance));
        }
        events
    }

    /// Those of `tabs`, which share the frame of `instance`, are where it is from now on.
    fn share(&mut self, tabs: &[InstanceId], instance: &InstanceId) -> Vec<HostEvent> {
        let frame = self.window(instance).clone();
        let elsewhere = tabs.iter().filter_map(|tab| {
            let window = self.window(tab);
            let before = mem::replace(window, frame.clone());
            (before != frame).then(|| window.report(tab))
        });
        elsewhere.collect()
    }

    fn does(&mut self, request: &Request, arrangement: &Arrangement) -> Vec<HostEvent> {
        match request {
            Request::Open(spec) => self.opened(spec),
            Request::Rebuild(spec, _) => vec![HostEvent::Rebuilt(spec.instance.clone())],
            Request::Close(instance) => {
                self.windows.remove(instance);
                self.focused.take_if(|focused| focused == instance);
                vec![HostEvent::Closed(instance.clone())]
            }
            Request::Move(instance, spot) => self.put(instance, |own| own.0 = corner(*spot)),
            Request::Resize(instance, size) => self.put(instance, |own| own.1 = *size),
            Request::Focus(instance) => {
                let mut events = Vec::new();
                if self.window(instance).minimised {
                    events = self.minimise(instance, false, arrangement);
                }
                events.extend(self.give_keyboard(Some(instance)));
                events
            }
            Request::Press(instance, button) => self.pressed(instance, *button, arrangement),
            Request::Share(frames, out) => {
                let mut events = match out {
                    Some((left, Out::At(spot))) => self.put(left, |own| own.0 = corner(*spot)),
                    // The pointer says where that goes.
                    Some((_, Out::Held)) | None => Vec::new(),
                };
                for tabs in frames {
                    events.extend(self.share(tabs.windows(), tabs.known_as()));
                }
                events
            }
            Request::LayOut(windows) => {
                let each = windows.iter().flat_map(|(instance, area)| {
                    let window = self.window(instance);
                    let away = window.minimised || window.maximised;
                    let dpi = window.own.0.dpi;
                    let put = (!away).then(|| self.put(instance, |own| *own = area.window(dpi)));
                    put.into_iter().flatten()
                });
                each.collect()
            }
            _ => Vec::new(),
        }
    }

    fn window(&mut self, instance: &InstanceId) -> &mut Shown {
        self.windows.entry(instance.clone()).or_default()
    }

    fn opened(&mut self, spec: &WindowSpec) -> Vec<HostEvent> {
        let instance = spec.instance.clone();
        let window = Shown {
            own: (corner(spec.spot.unwrap_or(TOP_LEFT)), spec.size),
            minimised: false,
            maximised: spec.maximised,
        };
        let (corner, size) = window.place();
        self.windows.insert(instance.clone(), window);
        let focused = spec.keyboard == Keyboard::AtOnce;
        let state = WindowState {
            corner,
            size,
            seen: Area::of(corner, size),
            minimised: false,
            maximised: spec.maximised,
            aside: false,
            focused,
        };
        let mut events = vec![HostEvent::Opened { instance, state }];
        if focused {
            events.extend(self.give_keyboard(Some(&spec.instance)));
        }
        events
    }

    /// The window of `instance` goes to its own place, once that is as `change` has it. One that is
    /// minimised stays so.
    fn put(
        &mut self,
        instance: &InstanceId,
        change: impl FnOnce(&mut (Corner, Size)),
    ) -> Vec<HostEvent> {
        let window = self.window(instance);
        change(&mut window.own);
        window.maximised = false;
        vec![window.report(instance)]
    }

    /// The window of `instance` has the keyboard then, or if it is minimised, none has.
    fn pressed(
        &mut self,
        instance: &InstanceId,
        button: TitleButton,
        arrangement: &Arrangement,
    ) -> Vec<HostEvent> {
        let mut events = match button {
            TitleButton::Minimise => self.minimise(instance, true, arrangement),
            TitleButton::Restore if self.window(instance).minimised => {
                self.minimise(instance, false, arrangement)
            }
            TitleButton::Maximise | TitleButton::Restore => {
                let window = self.window(instance);
                window.maximised = button == TitleButton::Maximise;
                window.minimised = false;
                vec![window.report(instance)]
            }
        };
        let to = (button != TitleButton::Minimise).then_some(instance);
        events.extend(self.give_keyboard(to));
        events
    }

    /// The window of `to` has the keyboard from now on, or none has.
    fn give_keyboard(
        &mut self,
        to: Option<&InstanceId>,
    ) -> impl Iterator<Item = HostEvent> + use<> {
        let last = mem::replace(&mut self.focused, to.cloned());
        let blurred = last.filter(|last| Some(last) != to);
        let blurred = blurred.map(|instance| (instance, false));
        let given = to.map(|instance| (instance.clone(), true));
        let report = |(instance, focused)| HostEvent::Focused { instance, focused };
        blurred.into_iter().chain(given).map(report)
    }

    /// The group of `instance` is minimised, or comes back, as one.
    fn minimise(
        &mut self,
        instance: &InstanceId,
        minimised: bool,
        arrangement: &Arrangement,
    ) -> Vec<HostEvent> {
        let group = [instance].into_iter().chain(arrangement.others(instance));
        let each = group.map(|instance| {
            let window = self.window(instance);
            window.minimised = minimised;
            window.report(instance)
        });
        each.collect()
    }
}

/// Where a window is that is maximised on [`monitor`].
#[must_use]
pub fn maximised() -> (Corner, Size) {
    let corner = Corner {
        x: -8,
        y: -8,
        dpi: 96,
    };
    (corner, Size::nearest(Kind::App, 1920, 1050))
}

/// Where a window is that went to `spot` on a monitor without scaling.
fn corner(spot: Spot) -> Corner {
    match spot {
        Spot::Position(Position { x, y }) => Corner { x, y, dpi: 96 },
        Spot::Corner(corner) => corner,
    }
}
