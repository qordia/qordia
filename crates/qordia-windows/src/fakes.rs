//! A recording fake of the `WindowHost` port, for tests in any crate.
//!
//! Enable with `qordia-windows = { workspace = true, features = ["fakes"] }`.

use std::sync::{Arc, Barrier, Mutex};

use qordia_core::{ApprovalId, InstanceId, lock};

use crate::approving::{ApprovalText, Approver};
use crate::edge::Strip;
use crate::geometry::{Corner, Position, Size};
use crate::host::{Frame, HostError, HostEvent, Spot, WindowHost, WindowLook, WindowState};
use crate::monitor::{Area, Monitor};
use crate::spec::{Keyboard, WindowSpec};
use crate::text::{DeskText, Question, StoppedText};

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
    /// `WindowHost::show_apps`.
    ShowApps(bool),
    /// `WindowHost::show_sign_in`.
    ShowSignIn(bool),
    /// `WindowHost::raise_sign_in`.
    RaiseSignIn,
    /// `WindowHost::quit`.
    Quit,
}

impl Request {
    /// What a window system reports once it has done what this asks of a window. One that opens
    /// without a spot goes to the top left.
    #[must_use]
    pub fn report(&self) -> Option<HostEvent> {
        Some(match self.clone() {
            Self::Open(spec) => {
                let spot = spec.spot.unwrap_or(Spot::Position(Position { x: 0, y: 0 }));
                let state = WindowState {
                    corner: corner(spot),
                    size: spec.size,
                    maximised: false,
                    focused: spec.keyboard == Keyboard::AtOnce,
                };
                let instance = spec.instance;
                HostEvent::Opened { instance, state }
            }
            Self::Rebuild(spec, _) => HostEvent::Rebuilt(spec.instance),
            Self::Close(instance) => HostEvent::Closed(instance),
            Self::Move(instance, spot) => HostEvent::Moved {
                instance,
                corner: corner(spot),
            },
            Self::Resize(instance, size) => HostEvent::Resized {
                instance,
                size,
                maximised: false,
            },
            Self::Focus(instance) => HostEvent::Focused {
                instance,
                focused: true,
            },
            Self::Show(..)
            | Self::Reload(_)
            | Self::Ask(..)
            | Self::Retitle(..)
            | Self::Reserve(..)
            | Self::ShowApps(_)
            | Self::ShowSignIn(_)
            | Self::RaiseSignIn
            | Self::Quit => return None,
        })
    }
}

/// Where a window is that went to `spot` on a monitor without scaling.
fn corner(spot: Spot) -> Corner {
    match spot {
        Spot::Position(Position { x, y }) => Corner { x, y, dpi: 96 },
        Spot::Corner(corner) => corner,
    }
}

/// Records every request. Reports nothing by itself: tests feed `HostEvent`s to the code
/// under test, the way the real host would later.
#[derive(Debug)]
pub struct FakeWindowHost {
    requests: Mutex<Vec<Request>>,
    refuse: Mutex<Option<HostError>>,
    monitors: Mutex<Vec<Monitor>>,
    frame: Mutex<Frame>,
    tray_icons: Mutex<Vec<Option<Vec<u8>>>>,
    splashes: Mutex<Vec<bool>>,
    looks: Mutex<Vec<(InstanceId, WindowLook)>>,
    text: Mutex<Option<DeskText>>,
}

/// A monitor of 1920 by 1080 pixels with nothing on it.
#[must_use]
pub fn monitor() -> Monitor {
    let area = Area {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    Monitor {
        name: Some("main".to_owned()),
        area,
        work: area,
        dpi: 96,
    }
}

impl Default for FakeWindowHost {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeWindowHost {
    /// A host with one [`monitor`] that accepts every request.
    #[must_use]
    pub fn new() -> Self {
        Self {
            requests: Mutex::default(),
            refuse: Mutex::default(),
            monitors: Mutex::new(vec![monitor()]),
            frame: Mutex::default(),
            tray_icons: Mutex::default(),
            splashes: Mutex::default(),
            looks: Mutex::default(),
            text: Mutex::default(),
        }
    }

    /// The frame the desk's windows were last asked to draw.
    pub fn frame(&self) -> Frame {
        *lock(&self.frame)
    }

    /// The tray icons the desk was asked to show since the last look, in order.
    pub fn tray_icons(&self) -> Vec<Option<Vec<u8>>> {
        core::mem::take(&mut *lock(&self.tray_icons))
    }

    /// What the desk's tray and About page were last asked to say.
    pub fn text(&self) -> Option<DeskText> {
        lock(&self.text).clone()
    }

    /// Whether the splash was asked to show or close, in order, since the last look.
    pub fn splashes(&self) -> Vec<bool> {
        core::mem::take(&mut *lock(&self.splashes))
    }

    /// How app windows were asked to look, in order, since the last look.
    pub fn looks(&self) -> Vec<(InstanceId, WindowLook)> {
        core::mem::take(&mut *lock(&self.looks))
    }

    /// Makes every later request fail with `error`.
    pub fn refuse_with(&self, error: HostError) {
        *lock(&self.refuse) = Some(error);
    }

    /// Makes `monitors` the only ones.
    pub fn plug(&self, monitors: Vec<Monitor>) {
        *lock(&self.monitors) = monitors;
    }

    /// The requests received so far, oldest first.
    #[must_use]
    pub fn requests(&self) -> Vec<Request> {
        lock(&self.requests).clone()
    }

    /// The requests received since the last call, oldest first.
    pub fn take(&self) -> Vec<Request> {
        std::mem::take(&mut *lock(&self.requests))
    }

    fn record(&self, request: Request) -> Result<(), HostError> {
        self.accept()?;
        lock(&self.requests).push(request);
        Ok(())
    }

    fn accept(&self) -> Result<(), HostError> {
        lock(&self.refuse).clone().map_or(Ok(()), Err)
    }
}

impl WindowHost for FakeWindowHost {
    fn open(&self, spec: WindowSpec) -> Result<(), HostError> {
        self.record(Request::Open(Box::new(spec)))
    }

    fn close(&self, instance: &InstanceId) -> Result<(), HostError> {
        self.record(Request::Close(instance.clone()))
    }

    fn move_to(&self, instance: &InstanceId, spot: Spot) -> Result<(), HostError> {
        self.record(Request::Move(instance.clone(), spot))
    }

    fn monitors(&self) -> Vec<Monitor> {
        lock(&self.monitors).clone()
    }

    fn resize(&self, instance: &InstanceId, size: Size) -> Result<(), HostError> {
        self.record(Request::Resize(instance.clone(), size))
    }

    fn focus(&self, instance: &InstanceId) -> Result<(), HostError> {
        self.record(Request::Focus(instance.clone()))
    }

    fn show(&self, instance: &InstanceId, shown: bool) -> Result<(), HostError> {
        self.record(Request::Show(instance.clone(), shown))
    }

    fn reload(&self, instance: &InstanceId) -> Result<(), HostError> {
        self.record(Request::Reload(instance.clone()))
    }

    fn rebuild(&self, spec: WindowSpec, stopped: Option<StoppedText>) -> Result<(), HostError> {
        self.record(Request::Rebuild(Box::new(spec), stopped))
    }

    fn ask(&self, instance: &InstanceId, question: Question) -> Result<(), HostError> {
        self.record(Request::Ask(instance.clone(), question))
    }

    fn retitle(&self, instance: &InstanceId, title: &str) -> Result<(), HostError> {
        self.record(Request::Retitle(instance.clone(), title.to_owned()))
    }

    fn dress(&self, instance: &InstanceId, look: WindowLook) -> Result<(), HostError> {
        let accepted = self.accept();
        accepted.map(|()| lock(&self.looks).push((instance.clone(), look)))
    }

    fn reserve(&self, instance: &InstanceId, strip: Option<Strip>) -> Result<(), HostError> {
        self.record(Request::Reserve(instance.clone(), strip))
    }

    /// Not so, as of a host off Windows.
    fn blocks_capture(&self) -> bool {
        false
    }

    /// Keeps none, as a host off Windows.
    fn keeps_edges(&self) -> bool {
        false
    }

    fn show_apps(&self, shown: bool) {
        lock(&self.requests).push(Request::ShowApps(shown));
    }

    fn show_sign_in(&self, shown: bool) {
        lock(&self.requests).push(Request::ShowSignIn(shown));
    }

    fn raise_sign_in(&self) {
        lock(&self.requests).push(Request::RaiseSignIn);
    }

    fn quit(&self) {
        lock(&self.requests).push(Request::Quit);
    }

    fn set_frame(&self, frame: Frame) {
        *lock(&self.frame) = frame;
    }

    fn set_tray_icon(&self, png: Option<Vec<u8>>) {
        lock(&self.tray_icons).push(png);
    }

    fn set_text(&self, text: DeskText) {
        *lock(&self.text) = Some(text);
    }

    fn theme_file_url(&self, file: &str) -> Option<String> {
        Some(format!("theme:{file}"))
    }

    fn show_splash(&self, shown: bool) {
        lock(&self.splashes).push(shown);
    }
}

/// The `Approver` port in memory: what it shows, until the runtime closes it.
#[derive(Debug, Default)]
pub struct FakeApprover {
    shown: Mutex<Vec<(ApprovalId, ApprovalText)>>,
    gate: Mutex<Option<Arc<Barrier>>>,
}

impl FakeApprover {
    /// The approvals that show, oldest first.
    #[must_use]
    pub fn shown(&self) -> Vec<(ApprovalId, ApprovalText)> {
        lock(&self.shown).clone()
    }

    /// Those that show, oldest first, which it forgets.
    #[must_use]
    pub fn take(&self) -> Vec<(ApprovalId, ApprovalText)> {
        core::mem::take(&mut lock(&self.shown))
    }

    /// Holds up the next approval that closes, between two waits of another thread at the gate.
    #[must_use]
    pub fn hold_up(&self) -> Arc<Barrier> {
        let gate = Arc::new(Barrier::new(2));
        *lock(&self.gate) = Some(Arc::clone(&gate));
        gate
    }
}

impl Approver for FakeApprover {
    fn show(&self, id: &ApprovalId, text: &ApprovalText) {
        lock(&self.shown).push((id.clone(), text.clone()));
    }

    fn close(&self, id: &ApprovalId) {
        lock(&self.shown).retain(|(shown, _)| shown != id);
        let gate = lock(&self.gate).take();
        if let Some(gate) = gate {
            gate.wait();
            gate.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Scheme;
    use qordia_core::fakes::SequentialIdGen;

    #[test]
    fn records_requests_until_told_to_refuse() {
        let host = FakeWindowHost::new();
        let instance = InstanceId::generate(&SequentialIdGen::new());
        host.focus(&instance).unwrap();
        host.close(&instance).unwrap();
        assert_eq!(
            host.requests(),
            [
                Request::Focus(instance.clone()),
                Request::Close(instance.clone())
            ]
        );
        assert_eq!(host.frame(), Frame::default());
        let dark = Frame {
            scheme: Scheme::Dark,
            ..Frame::default()
        };
        host.set_frame(dark);
        assert_eq!(host.frame(), dark);
        host.set_tray_icon(Some(b"png".to_vec()));
        host.set_tray_icon(None);
        assert_eq!(host.tray_icons(), [Some(b"png".to_vec()), None]);
        assert_eq!(host.tray_icons(), Vec::<Option<Vec<u8>>>::new());
        host.show_splash(true);
        host.show_splash(false);
        assert_eq!(host.splashes(), [true, false]);
        assert_eq!(host.splashes(), Vec::<bool>::new());
        let refusal = HostError::Failed("closing down".to_owned());
        host.refuse_with(refusal.clone());
        assert_eq!(host.close(&instance), Err(refusal));
        assert_eq!(host.take().len(), 2);
        assert_eq!(host.requests(), []);
    }
}
