//! The Qordia runtime compiled to WebAssembly for `@qordia/testing`: the one the shell runs, with
//! its windows in memory, so app tests exercise the one implementation. Only strings and numbers
//! cross the boundary, so the same code runs in native tests.
#![forbid(unsafe_code)]

mod approvals;
mod done;
mod modules;
mod monitors;
mod programs;
mod servers;
mod sign_in;
mod strings;

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use qordia_audit::Auditor;
use qordia_auth::fakes::{FakeEntropy, FakePresence};
use qordia_core::fakes::{FakeClock, SequentialIdGen};
use qordia_core::{AppId, Clock, InstanceId, Timestamp, lock};
use qordia_fdc3::fakes::RecordingTransport;
use qordia_manifest::Hotkey;
use qordia_permissions::Command;
use qordia_runtime::fakes::{RecordingEvents, RecordingNotifier, RecordingOutbound};
use qordia_runtime::{Caller, Hotkeys, Ports, Runtime, RuntimeError};
use qordia_theme::SystemLook;
use qordia_theme::fakes::SetLook;
use qordia_windows::fakes::{FakeApprover, FakeWindowHost, Request};
use qordia_windows::{Approver, HostEvent, Kind};
use qordia_workspace::fakes::MemoryStore;
use serde::Deserialize;
use serde_json::{Value, json};
use url::Url;
use wasm_bindgen::prelude::wasm_bindgen;

use done::{Answered, Asked, Delivery, Done, Happened, Started};
use modules::{locks, registry};
use programs::Programs;
use servers::outward;
use sign_in::Provider;
use strings::{desk_strings, system_locale};

/// Where a test desk's manifest claims to come from. Relative URLs, such as image paths,
/// resolve against it as they would for a desk served over https.
const LOCATION: &str = "https://desk.example/qordia.json";

/// A test desk: the runtime for the apps of one platform manifest.
#[wasm_bindgen]
pub struct Desk {
    runtime: Runtime,
    host: Arc<FakeWindowHost>,
    sent: Arc<RecordingTransport>,
    events: Arc<RecordingEvents>,
    notifier: Arc<RecordingNotifier>,
    approver: Arc<FakeApprover>,
    clock: Arc<FakeClock>,
    appearance: Arc<SetLook>,
    provider: Provider,
    outbound: Arc<RecordingOutbound>,
    programs: Programs,
    answers: Arc<Mutex<Vec<Answered>>>,
    /// The window with the keyboard.
    focused: Cell<Option<InstanceId>>,
}

/// What a test may choose of its desk.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Options {
    /// What machine policy locks, as `LockedSettings` lists it.
    locked: Vec<String>,
    /// The desk's strings: catalogs by locale.
    strings: BTreeMap<String, Value>,
    /// The system's locale.
    locale: Option<String>,
    /// Whether it starts as `--dev` starts one.
    dev: bool,
    /// Whether anyone is there to approve what agents do.
    approves: bool,
}

/// A test desk has no hotkeys: a test runs a command itself.
struct NoHotkeys;

impl Hotkeys for NoHotkeys {
    fn set(&self, _: &[Hotkey]) {}
}

/// Records what the desk does, as the runtime wants, for nobody to keep.
fn unkept(clock: Arc<FakeClock>) -> Arc<Auditor> {
    let origin = qordia_audit::fakes::origin();
    Arc::new(Auditor::new(origin, clock, Vec::new()))
}

#[wasm_bindgen]
impl Desk {
    /// A desk for `manifest`, a platform manifest (`qordia.json`) as JSON, with the modules of
    /// `modules`, a JSON array of module manifests (`qordia-module.json`), as `options` has it, a
    /// JSON object of [`Options`], at `now`. [`start`] starts it.
    ///
    /// [`start`]: Desk::start
    ///
    /// # Errors
    ///
    /// The manifests' problems, each with its fix, the problems of the modules when the desk
    /// would leave one out, or a problem of `options`, such as an entry of `locked` that names no
    /// setting or command.
    #[wasm_bindgen(constructor)]
    pub fn new(manifest: &str, modules: &str, options: &str, now: u64) -> Result<Desk, String> {
        let options: Options = serde_json::from_str(options).map_err(|e| e.to_string())?;
        let location = Url::parse(LOCATION).map_err(|e| e.to_string())?;
        let manifest =
            qordia_manifest::parse(manifest.as_bytes(), &location).map_err(|e| e.to_string())?;
        let mut modules = registry(&manifest, modules, &location)?;
        modules.set_locks(locks(&options.locked)?);
        let strings = desk_strings(options.strings, &mut modules)?;
        let host = Arc::new(FakeWindowHost::new());
        let sent = Arc::new(RecordingTransport::new());
        let events = Arc::new(RecordingEvents::default());
        let notifier = Arc::new(RecordingNotifier::default());
        let approver = Arc::new(FakeApprover::default());
        let clock = Arc::new(FakeClock::new(Timestamp::from_millis(now)));
        let provider = Provider::default();
        let outbound = Arc::new(RecordingOutbound::default());
        let programs = Programs::default();
        let appearance = Arc::new(SetLook::default());
        let ports = Ports {
            host: host.clone(),
            approver: options
                .approves
                .then(|| approver.clone() as Arc<dyn Approver>),
            ids: Arc::new(SequentialIdGen::new()),
            events: events.clone(),
            transport: sent.clone(),
            bridge: Some(programs.bridge.clone()),
            processes: None,
            outbound: outbound.clone(),
            clock: clock.clone(),
            idp: provider.idp.clone(),
            browser: provider.browser.clone(),
            secrets: servers::keys(&manifest)?,
            presence: Arc::new(FakePresence::default()),
            entropy: Arc::new(FakeEntropy::default()),
            state: Arc::new(MemoryStore::new()),
            sync: None,
            notifier: notifier.clone(),
            hotkeys: Arc::new(NoHotkeys),
            audit: unkept(clock.clone()),
            telemetry: None,
            appearance: appearance.clone(),
        };
        let desk = Self {
            runtime: Runtime::new(manifest, modules, ports)
                .with_dev(options.dev)
                .with_strings(strings, system_locale(options.locale)?),
            host,
            sent,
            events,
            notifier,
            approver,
            clock,
            appearance,
            provider,
            outbound,
            programs,
            answers: Arc::default(),
            focused: Cell::new(None),
        };
        Ok(desk)
    }

    /// Starts the desk and signs its user in, if it has sign-in, which opens the start workspace
    /// and the modules' windows. It closes the workspace's, as a test opens the windows it wants,
    /// and returns the modules' as launches. Call it once, before any other input.
    ///
    /// # Errors
    ///
    /// When a window could not open or close.
    pub fn start(&self) -> Result<String, String> {
        self.runtime.start();
        let (user, sign_in) = (Caller::SignIn, Command::SignIn);
        self.runtime
            .call(&user, sign_in, &json!({}), Box::new(drop));
        let (modules, apps): (Vec<_>, Vec<_>) = self
            .settle()?
            .0
            .into_iter()
            .partition(|window| window.module);
        for window in apps {
            let instance = InstanceId::parse(&window.instance_id).map_err(|e| e.to_string())?;
            let closed = self.runtime.on_host_event(&HostEvent::Closed(instance));
            closed.map_err(|e| e.to_string())?;
        }
        // No page has joined yet to hear what starting did.
        self.done()?;
        let started = Done {
            launches: modules,
            ..Done::default()
        };
        serde_json::to_string(&started).map_err(|e| e.to_string())
    }

    /// Opens a window of the app `app_id`, as the desk's user would, or has a program join as it if
    /// it has none, and returns its instance id. The next input reports what else that did.
    ///
    /// # Errors
    ///
    /// When the manifest has no such app, or the desk has as many windows or programs as it can hold.
    pub fn open(&self, app_id: &str) -> Result<String, String> {
        let app = AppId::parse(app_id).map_err(|e| e.to_string())?;
        let instance = match self.runtime.launch_app(&app) {
            Err(RuntimeError::NoWindows(_)) => self.programs.join(&self.runtime, &app),
            opened => opened,
        };
        let instance = instance.map_err(|e| e.to_string())?;
        self.settle()?;
        Ok(instance.to_string())
    }

    /// The page in the window of `instance_id` joins the desktop agent, at `now` (milliseconds
    /// since the Unix epoch), as a program did already. Returns what the runtime did, as JSON.
    ///
    /// # Errors
    ///
    /// When no such window is open.
    pub fn connect(&self, instance_id: &str, now: u64) -> Result<String, String> {
        self.clock.set(Timestamp::from_millis(now));
        let instance = InstanceId::parse(instance_id).map_err(|e| e.to_string())?;
        if !self.programs.has(&instance) {
            let joined = self.runtime.fdc3_connect(&instance, || {});
            joined.map_err(|e| e.to_string())?;
        }
        self.done()
    }

    /// Runs `command` with `args`, as JSON, for the page or program `instance_id`, at
    /// `now`. Returns what the runtime did, as JSON. Its answer to this call has the `number` of
    /// it, and may come with a later input.
    ///
    /// # Errors
    ///
    /// When the instance id or the JSON is malformed, or there is no such command.
    pub fn call(
        &self,
        number: u32,
        instance_id: &str,
        command: &str,
        args: &str,
        now: u64,
    ) -> Result<String, String> {
        self.clock.set(Timestamp::from_millis(now));
        let instance = InstanceId::parse(instance_id).map_err(|e| e.to_string())?;
        let caller = match self.runtime.window_key(&instance) {
            Ok((Kind::Module, _)) => Caller::Module(instance),
            _ if self.programs.has(&instance) => Caller::Bridge(instance),
            _ => Caller::App(instance),
        };
        let known = Command::named(command);
        let command = known.ok_or_else(|| format!("no command is named `{command}`"))?;
        let args: Value = serde_json::from_str(args).map_err(|e| e.to_string())?;
        let answers = Arc::clone(&self.answers);
        let reply = move |answer| lock(&answers).push((number, answer));
        programs::call(&self.runtime, &caller, command, &args, Box::new(reply));
        self.done()
    }

    /// Lets time pass until `now`. Returns what the runtime did, as JSON.
    ///
    /// # Errors
    ///
    /// When the runtime refuses what its window host reports.
    pub fn tick(&self, now: u64) -> Result<String, String> {
        self.clock.set(Timestamp::from_millis(now));
        self.runtime.tick();
        self.done()
    }

    /// Changes the monitors to `monitors`, a JSON list of monitors in physical pixels with the
    /// primary one first, at `now`, and lets the desk tick until the change settles, so modules
    /// hear of it. Returns what the runtime did, as JSON.
    ///
    /// # Errors
    ///
    /// When `monitors` are not monitors, or the runtime refuses what its window host reports.
    pub fn plug(&self, monitors: &str, now: u64) -> Result<String, String> {
        let monitors = monitors::monitors(monitors)?;
        self.clock.set(Timestamp::from_millis(now));
        // A test desk ticks only as tests wait, so it may not have seen the monitors as they
        // were. Before and after the change: one tick to see the monitors, one to settle them.
        self.runtime.tick();
        self.runtime.tick();
        self.host.plug(monitors);
        self.runtime.tick();
        self.runtime.tick();
        self.done()
    }

    /// Has the system ask from `now` for dark rather than light, for high contrast, and for less
    /// motion, as the user sets them, and lets the desk see it. Returns what the runtime did, as
    /// JSON.
    ///
    /// # Errors
    ///
    /// When the runtime refuses what its window host reports.
    pub fn look(
        &self,
        dark: bool,
        high_contrast: bool,
        reduced_motion: bool,
        now: u64,
    ) -> Result<String, String> {
        self.appearance.set(SystemLook {
            dark,
            high_contrast,
            reduced_motion,
            ..SystemLook::default()
        });
        self.tick(now)
    }
}

impl Desk {
    /// What the runtime did, as JSON.
    fn done(&self) -> Result<String, String> {
        let (launches, reloads) = self.settle()?;
        let bridge = &self.programs.bridge;
        let ended = bridge.take_ended();
        for (instance, _) in &ended {
            self.runtime.bridge_left(instance);
        }
        let messages = self.sent.take().into_iter().chain(bridge.sent.take());
        let events = self.events.take().into_iter().chain(bridge.events.take());
        let done = Done {
            messages: messages
                .map(|(to, message)| Delivery { to, message })
                .collect(),
            events: events.map(Happened::from).collect(),
            launches,
            reloads,
            answers: std::mem::take(&mut *lock(&self.answers)),
            notifications: self.notifier.take(),
            approvals: self.approver.take().into_iter().map(Asked::from).collect(),
            outward: self.outbound.take().into_iter().map(outward).collect(),
            ended: ended
                .into_iter()
                .map(|(to, why)| (to.to_string(), why))
                .collect(),
        };
        serde_json::to_string(&done).map_err(|e| e.to_string())
    }

    /// Does at once what the runtime asked of the sign-in provider and its window host, and
    /// returns the windows it opened and the module windows it loaded again. Every window is open
    /// once this returns, so no call waits for one, and the page of each window loaded again has
    /// gone.
    fn settle(&self) -> Result<(Vec<Started>, Vec<String>), String> {
        self.provider.answer(&self.runtime, self.clock.now());
        let (mut launches, mut reloads) = (Vec::new(), Vec::new());
        // Windows that close may make room for others, which open in the second pass.
        for request in (0..2).flat_map(|_| self.host.take()) {
            match &request {
                Request::Open(spec) => launches.push(Started {
                    instance_id: spec.instance.to_string(),
                    app_id: spec.app.to_string(),
                    module: spec.kind == Kind::Module,
                }),
                Request::Reload(instance) => {
                    self.runtime.page_left(instance);
                    reloads.push(instance.to_string());
                }
                _ => {}
            }
            for report in self.reports(&request) {
                let taken = self.runtime.on_host_event(&report);
                taken.map_err(|e| e.to_string())?;
            }
        }
        Ok((launches, reloads))
    }

    /// What a desktop would report after `request`. A window that opens has the keyboard.
    fn reports(&self, request: &Request) -> impl Iterator<Item = HostEvent> {
        let opened = match request {
            Request::Open(spec) => Some(&spec.instance),
            Request::Focus(instance) => Some(instance),
            _ => None,
        };
        let focused = opened.and_then(|instance| {
            let last = self.focused.replace(Some(instance.clone()));
            last.filter(|last| last != instance)
        });
        let blurred = focused.map(|instance| HostEvent::Focused {
            instance,
            focused: false,
        });
        blurred.into_iter().chain(request.report())
    }
}
