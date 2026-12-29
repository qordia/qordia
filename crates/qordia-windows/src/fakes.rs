//! Fakes of the crate's ports, for tests in any crate.
//!
//! Enable with `qordia-windows = { workspace = true, features = ["fakes"] }`.

mod approver;
mod request;

use std::mem;
use std::sync::Mutex;

use qordia_core::{InstanceId, lock};

use crate::arrangement::Arrangement;
use crate::edge::Strip;
use crate::event::HostEvent;
use crate::geometry::Size;
use crate::host::{HostError, Spot, TitleButton, WindowHost};
use crate::look::{Frame, WindowLook};
use crate::monitor::{Area, Monitor};
use crate::snapping::Snapping;
use crate::spec::WindowSpec;
use crate::tabbing::{Out, Tabbing};
use crate::text::{DeskText, Question, StoppedText};

pub use approver::FakeApprover;
use request::Desktop;
pub use request::{Request, maximised};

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
    snaps: Mutex<bool>,
    snapping: Mutex<Option<Snapping>>,
    tabbing: Mutex<Option<Tabbing>>,
    arrangement: Mutex<Arrangement>,
    reported: Mutex<Vec<Vec<InstanceId>>>,
    text: Mutex<Option<DeskText>>,
    desktop: Mutex<Desktop>,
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
            snaps: Mutex::new(true),
            snapping: Mutex::default(),
            tabbing: Mutex::default(),
            arrangement: Mutex::default(),
            reported: Mutex::default(),
            text: Mutex::default(),
            desktop: Mutex::default(),
        }
    }

    /// The frame the desk's windows were last asked to draw.
    pub fn frame(&self) -> Frame {
        *lock(&self.frame)
    }

    /// The tray icons the desk was asked to show since the last look, in order.
    pub fn tray_icons(&self) -> Vec<Option<Vec<u8>>> {
        mem::take(&mut *lock(&self.tray_icons))
    }

    /// What the desk's tray and About page were last asked to say.
    pub fn text(&self) -> Option<DeskText> {
        lock(&self.text).clone()
    }

    /// Whether the splash was asked to show or close, in order, since the last look.
    pub fn splashes(&self) -> Vec<bool> {
        mem::take(&mut *lock(&self.splashes))
    }

    /// How app windows were asked to look, in order, since the last look.
    pub fn looks(&self) -> Vec<(InstanceId, WindowLook)> {
        mem::take(&mut *lock(&self.looks))
    }

    /// How windows meet each other now.
    #[must_use]
    pub fn snapping(&self) -> Option<Snapping> {
        lock(&self.snapping).clone()
    }

    /// How windows share frames now.
    #[must_use]
    pub fn tabbing(&self) -> Option<Tabbing> {
        lock(&self.tabbing).clone()
    }

    /// The windows that belong together, as the desk said last.
    pub fn arrangement(&self) -> Arrangement {
        lock(&self.arrangement).clone()
    }

    /// Has no windows snap together from now on, as a host off Windows.
    pub fn snap_none(&self) {
        *lock(&self.snaps) = false;
    }

    /// The windows that it was to report at once, for each time since the last look.
    pub fn reported(&self) -> Vec<Vec<InstanceId>> {
        mem::take(&mut *lock(&self.reported))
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
        mem::take(&mut *lock(&self.requests))
    }

    /// What a window system reports once it has done what `request` asks of windows.
    pub fn reports(&self, request: &Request) -> Vec<HostEvent> {
        lock(&self.desktop).reports(request, &lock(&self.arrangement))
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

    fn press(&self, instance: &InstanceId, button: TitleButton) -> Result<(), HostError> {
        self.record(Request::Press(instance.clone(), button))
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

    fn snaps(&self) -> bool {
        *lock(&self.snaps)
    }

    fn snap(&self, how: Option<Snapping>) {
        *lock(&self.snapping) = how;
    }

    fn set_tabs(&self, how: Option<Tabbing>) {
        *lock(&self.tabbing) = how;
    }

    fn arrange(&self, arrangement: &Arrangement, out: Option<(&InstanceId, Out)>) {
        let before = mem::replace(&mut *lock(&self.arrangement), arrangement.clone());
        if before.frames() != arrangement.frames() {
            let out = out.map(|(instance, out)| (instance.clone(), out));
            lock(&self.requests).push(Request::Share(arrangement.frames().to_vec(), out));
        }
    }

    fn lay_out(&self, windows: &[(InstanceId, Area)]) -> Result<(), HostError> {
        if !self.snaps() {
            return Err(HostError::Failed("no windows snap here".to_owned()));
        }
        self.record(Request::LayOut(windows.to_vec()))
    }

    fn report_now(&self, windows: &[InstanceId]) {
        lock(&self.reported).push(windows.to_vec());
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

#[cfg(test)]
mod tests;
