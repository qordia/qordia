//! A desk on fake ports: a recording window host, sequential ids, a recording event sink, a
//! recording transport, a fake clock and a canned fetcher.

use std::cell::Cell;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, sync_channel};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use qordia_audit::fakes::{RecordedAudit, RecordedTelemetry, recorded};
use qordia_auth::fakes::{FakeBrowser, FakeEntropy, FakeIdp, FakePresence, MemorySecrets};
use qordia_auth::{SecretStore, SecretString};
use qordia_core::fakes::{FakeClock, SequentialIdGen};
use qordia_core::{AppId, InstanceId, Timestamp};
use qordia_fdc3::fakes::RecordingTransport;
use qordia_manifest::Manifest;
use qordia_modules::Registry;
use qordia_permissions::Command;
use qordia_runtime::fakes::{
    FakeProcesses, RecordingBridge, RecordingEvents, RecordingHotkeys, RecordingNotifier,
    RecordingOutbound,
};
use qordia_runtime::{
    Caller, Fetch, FetchError, Fetched, ManifestSource, Ports, Runtime, StateService, StateSync,
};
use qordia_theme::fakes::SetLook;
use qordia_windows::fakes::{FakeApprover, FakeWindowHost, Request};
use qordia_windows::{Area, Corner, HostEvent, Size, WindowState};
use qordia_workspace::fakes::MemoryStore;
use serde_json::{Value, json};
use url::Url;

pub(crate) use crate::answered::Answered;
use crate::loading::fixture_manifest;
pub(crate) use crate::signing::{
    ISSUER, desk_with_sign_in, manifest_signing_in, manifest_with_sign_in, open_asked, respond,
    session_entry, sign_in, sign_in_page, sign_in_settings, sign_out, signed_in, signed_in_on,
};

pub(crate) fn fixture_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

pub(crate) fn fixture(name: &str) -> ManifestSource {
    ManifestSource::File(fixture_path(name))
}

/// Runs a future that completes without waiting, as every fake here does.
pub(crate) fn now<F: Future>(future: F) -> F::Output {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(output) => output,
        Poll::Pending => panic!("the fake future was pending"),
    }
}

/// Answers every fetch with one body, as if served from `url`.
pub(crate) struct CannedFetch(pub(crate) Result<Fetched, FetchError>);

impl Fetch for CannedFetch {
    fn fetch(
        &self,
        _url: &Url,
        _max: usize,
        _authorization: Option<&SecretString>,
    ) -> impl Future<Output = Result<Fetched, FetchError>> + Send {
        std::future::ready(self.0.clone())
    }
}

pub(crate) fn no_fetch() -> CannedFetch {
    CannedFetch(Err(FetchError::Failed("not used".to_owned())))
}

/// Where the fake host opens every window.
pub(crate) const STATE: WindowState = WindowState {
    corner: Corner {
        x: 100,
        y: 80,
        dpi: 96,
    },
    size: Size::DEFAULT,
    seen: Area {
        x: 100,
        y: 80,
        width: 1024,
        height: 798,
    },
    minimised: false,
    maximised: false,
    aside: false,
    focused: true,
};

pub(crate) struct Desk {
    pub(crate) runtime: Runtime,
    pub(crate) host: Arc<FakeWindowHost>,
    /// The windows that ask the user to approve what agents do.
    pub(crate) approver: Arc<FakeApprover>,
    pub(crate) events: Arc<RecordingEvents>,
    pub(crate) notifier: Arc<RecordingNotifier>,
    pub(crate) hotkeys: Arc<RecordingHotkeys>,
    pub(crate) sent: Arc<RecordingTransport>,
    pub(crate) bridge: Arc<RecordingBridge>,
    pub(crate) processes: Arc<FakeProcesses>,
    /// What agents ask of models and MCP servers.
    pub(crate) outbound: Arc<RecordingOutbound>,
    pub(crate) clock: Arc<FakeClock>,
    pub(crate) idp: Arc<FakeIdp>,
    pub(crate) browser: Arc<FakeBrowser>,
    pub(crate) secrets: Arc<MemorySecrets>,
    pub(crate) presence: Arc<FakePresence>,
    pub(crate) entropy: Arc<FakeEntropy>,
    pub(crate) audited: Arc<RecordedAudit>,
    pub(crate) traced: Arc<RecordedTelemetry>,
    /// What the system asks the desk to look like.
    pub(crate) look: Arc<SetLook>,
    /// Who signs in.
    pub(crate) user: Cell<&'static str>,
    /// What is on the computer, for a desk that starts later.
    pub(crate) store: Arc<MemoryStore>,
    /// Hears when a sync is due.
    pub(crate) due: Receiver<()>,
    posted: Cell<u32>,
}

impl Desk {
    /// A new run of this desk.
    pub(crate) fn again(&self) -> Self {
        let next = desk_on(self.store.clone());
        next.runtime.start();
        next
    }

    /// A new run of this desk, on `manifest`, with the session it kept for the next start.
    pub(crate) fn again_on(&self, manifest: Manifest) -> Self {
        let entry = session_entry(self);
        let kept = self.secrets.load(&entry).unwrap().unwrap();
        let next = desk_for(manifest, self.store.clone());
        next.secrets.save(&entry, &kept).unwrap();
        next.runtime.start();
        next
    }

    /// Does what the runtime asked of the host until it asks for no more, and returns that.
    pub(crate) fn serve(&self) -> Vec<Request> {
        let mut served = Vec::new();
        while let requests @ [_, ..] = &self.host.take()[..] {
            for request in requests {
                self.happens(request);
            }
            served.extend_from_slice(requests);
        }
        served
    }

    /// The window system does what `request` asks, whether the desk asked or not.
    pub(crate) fn happens(&self, request: &Request) {
        for event in self.host.reports(request) {
            self.runtime.on_host_event(&event).unwrap();
        }
    }

    /// Lets `time` pass.
    pub(crate) fn wait(&self, time: Duration) {
        self.clock.advance(time);
        self.runtime.tick();
    }

    /// Leaves the desk idle until it locks.
    pub(crate) fn idle(&self) {
        self.presence.set(Duration::from_mins(15));
        self.wait(Duration::from_mins(15));
    }

    /// Comes back to the locked desk and signs in again.
    pub(crate) fn come_back(&self) {
        self.presence.set(Duration::ZERO);
        self.runtime.tick();
        sign_in(self);
    }

    /// Reports the window of `instance` open, as the host would.
    pub(crate) fn opened(&self, instance: &InstanceId) {
        let instance = instance.clone();
        let opened = HostEvent::Opened {
            instance,
            state: STATE,
        };
        self.runtime.on_host_event(&opened).unwrap();
    }

    /// The types of the events since the last look, such as `app.launched`.
    pub(crate) fn event_types(&self) -> Vec<Value> {
        let events = self.events.take().into_iter();
        events.map(|(mut event, _)| event["type"].take()).collect()
    }

    /// The events of the type `kind` since the last look, each with who heard it.
    pub(crate) fn events_of(&self, kind: &str) -> Vec<(Value, Vec<InstanceId>)> {
        let events = self.events.take().into_iter();
        events.filter(|(event, _)| event["type"] == kind).collect()
    }

    /// An instance of `app` whose window is open.
    pub(crate) fn open(&self, app_id: &str) -> InstanceId {
        let instance = self.runtime.launch_app(&app(app_id)).unwrap();
        self.opened(&instance);
        instance
    }

    /// Calls `command` from the page of `from`.
    pub(crate) fn call(&self, from: &InstanceId, command: Command, args: &Value) -> Answered {
        self.call_as(&Caller::App(from.clone()), command, args)
    }

    pub(crate) fn call_module(
        &self,
        from: &InstanceId,
        command: Command,
        args: &Value,
    ) -> Answered {
        self.call_as(&Caller::Module(from.clone()), command, args)
    }

    pub(crate) fn call_as(&self, caller: &Caller, command: Command, args: &Value) -> Answered {
        let answered = Answered::default();
        let slot = answered.clone();
        let reply = Box::new(move |answer: Result<_, _>| {
            slot.set(answer.map(|answer| serde_json::to_value(answer).unwrap()));
        });
        self.runtime.call(caller, command, args, reply);
        answered
    }

    /// Reports the window of `instance` open, and its page joins the agent.
    pub(crate) fn join(&self, instance: &InstanceId) {
        self.opened(instance);
        self.runtime.fdc3_connect(instance, || {}).unwrap();
    }

    /// An instance of `app` whose window is open and whose page has joined the agent.
    pub(crate) fn joined(&self, app_id: &str) -> InstanceId {
        let instance = self.runtime.launch_app(&app(app_id)).unwrap();
        self.join(&instance);
        instance
    }

    /// Posts an FDC3 request from `from`, under a request id of its own.
    pub(crate) fn post(&self, from: &InstanceId, kind: &str, payload: &Value) {
        let request = self.request(kind, payload);
        self.runtime.fdc3_post(from, &request).unwrap();
    }

    /// An FDC3 request, as JSON, under a request id of its own.
    pub(crate) fn request(&self, kind: &str, payload: &Value) -> String {
        self.posted.set(self.posted.get() + 1);
        let request = format!("r{}", self.posted.get());
        let meta = json!({ "requestUuid": request, "timestamp": "2026-12-02T11:30:00.000Z" });
        json!({ "type": kind, "meta": meta, "payload": payload }).to_string()
    }

    /// The one message sent since the last look, with its instance.
    pub(crate) fn one_sent(&self) -> (String, Value) {
        let mut sent = self.sent.take();
        assert_eq!(sent.len(), 1, "{sent:?}");
        sent.remove(0)
    }
}

pub(crate) fn desk() -> Desk {
    desk_on(Arc::default())
}

/// The desk, with what `store` has.
pub(crate) fn desk_on(store: Arc<MemoryStore>) -> Desk {
    desk_for(fixture_manifest(), store)
}

/// The test desk, `tests/fixtures/qordia.json`, as `edit` changes it.
pub(crate) fn fixture_with(edit: impl FnOnce(&mut Value)) -> Manifest {
    let text = std::fs::read(fixture_path("qordia.json")).unwrap();
    let mut manifest: Value = serde_json::from_slice(&text).unwrap();
    edit(&mut manifest);
    let location = Url::from_file_path(fixture_path("qordia.json")).unwrap();
    qordia_manifest::parse(manifest.to_string().as_bytes(), &location).unwrap()
}

pub(crate) fn desk_for(manifest: Manifest, store: Arc<MemoryStore>) -> Desk {
    desk_with(manifest, Registry::default(), store, None)
}

/// The desk's other fakes.
#[derive(Default)]
struct Fakes {
    approver: Arc<FakeApprover>,
    idp: Arc<FakeIdp>,
    browser: Arc<FakeBrowser>,
    secrets: Arc<MemorySecrets>,
    look: Arc<SetLook>,
    presence: Arc<FakePresence>,
    entropy: Arc<FakeEntropy>,
    traced: Arc<RecordedTelemetry>,
    processes: Arc<FakeProcesses>,
    outbound: Arc<RecordingOutbound>,
}

pub(crate) fn desk_with(
    manifest: Manifest,
    modules: Registry,
    store: Arc<MemoryStore>,
    services: impl IntoIterator<Item = Arc<dyn StateService>>,
) -> Desk {
    let (host, events, notifier, sent, hotkeys, bridge) = (
        Arc::new(FakeWindowHost::new()),
        Arc::new(RecordingEvents::default()),
        Arc::new(RecordingNotifier::default()),
        Arc::new(RecordingTransport::new()),
        Arc::new(RecordingHotkeys::default()),
        Arc::new(RecordingBridge::default()),
    );
    let clock = Arc::new(FakeClock::new(Timestamp::from_millis(1_796_211_045_123)));
    let ((audit, audited), (due, dues)) = (recorded(clock.clone()), sync_channel(1));
    let fakes = Fakes::default();
    let ports = Ports {
        host: host.clone(),
        approver: Some(fakes.approver.clone()),
        ids: Arc::new(SequentialIdGen::new()),
        events: events.clone(),
        notifier: notifier.clone(),
        hotkeys: hotkeys.clone(),
        transport: sent.clone(),
        bridge: Some(bridge.clone()),
        processes: Some(fakes.processes.clone()),
        outbound: fakes.outbound.clone(),
        clock: clock.clone(),
        idp: fakes.idp.clone(),
        browser: fakes.browser.clone(),
        secrets: fakes.secrets.clone(),
        presence: fakes.presence.clone(),
        entropy: fakes.entropy.clone(),
        state: store.clone(),
        sync: sync_of(&manifest, services, due),
        audit,
        telemetry: Some(fakes.traced.clone()),
        appearance: fakes.look.clone(),
    };
    Desk {
        runtime: Runtime::new(manifest, modules, ports),
        host,
        approver: fakes.approver,
        events,
        notifier,
        hotkeys,
        sent,
        bridge,
        processes: fakes.processes,
        outbound: fakes.outbound,
        clock,
        idp: fakes.idp,
        browser: fakes.browser,
        secrets: fakes.secrets,
        presence: fakes.presence,
        entropy: fakes.entropy,
        audited,
        traced: fakes.traced,
        look: fakes.look,
        user: Cell::new("alice"),
        store,
        due: dues,
        posted: Cell::new(0),
    }
}

/// What syncs the desk of `manifest` with `services`, one for each state service it names.
fn sync_of(
    manifest: &Manifest,
    services: impl IntoIterator<Item = Arc<dyn StateService>>,
    due: std::sync::mpsc::SyncSender<()>,
) -> Option<StateSync> {
    let remote = manifest.state().remote.iter().cloned();
    let services: Vec<_> = remote.zip(services).collect();
    (!services.is_empty()).then(|| StateSync { services, due })
}

/// Adds `prices` to `manifest`: a program outside the desk that publishes prices, and may keep
/// state for every user.
pub(crate) fn push_prices(manifest: &mut Value) {
    let prices = json!({ "appId": "prices", "title": "Prices", "type": "other", "details": {},
        "permissions": ["state.shared"] });
    manifest["apps"].as_array_mut().unwrap().push(prices);
}

pub(crate) fn app(id: &str) -> AppId {
    AppId::parse(id).unwrap()
}
