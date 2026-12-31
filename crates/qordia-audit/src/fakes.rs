//! A sink, records and events for tests in any crate.

mod fleet;

use core::time::Duration;
use std::sync::{Arc, Mutex};

use qordia_core::{AppId, ApprovalId, Clock, ErrorCode, InstanceId, Timestamp, lock};
use qordia_manifest::ModuleSource;
use qordia_types::audit_event_v1::{
    ApprovalAnswer, AuditMachine, AuditPolicy, AuditProgram, AuditRecord, AuditService,
    AuditServiceName, AuditType, PolicyLevel,
};
use qordia_types::state_v1::{DocumentKind, DocumentScope};
use url::Url;

use crate::{
    AgentEvent, Asking, AuditSink, Auditor, Caller, Context, Event, Failure, ModelUse, Origin,
    Place, Reached, Received, RuntimeFailure, Sealed, Span, Telemetry, ToolUse, TraceId, record,
};

pub use fleet::{MemoryFleet, check_fleet, heartbeat};

/// A sink that keeps what it is sent.
#[derive(Debug, Default)]
pub struct RecordedAudit(Mutex<Vec<Sealed>>);

impl RecordedAudit {
    /// The lines it was sent, in order.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        lock(&self.0)
            .iter()
            .map(|sealed| sealed.line.clone())
            .collect()
    }

    /// The records it was sent, in order.
    #[must_use]
    pub fn records(&self) -> Vec<AuditRecord> {
        lock(&self.0)
            .iter()
            .map(|sealed| sealed.record.clone())
            .collect()
    }

    /// The lines it was sent, with their records, in order.
    #[must_use]
    pub fn sealed(&self) -> Vec<Sealed> {
        lock(&self.0).clone()
    }

    /// The types of the records it was sent, in order.
    #[must_use]
    pub fn types(&self) -> Vec<AuditType> {
        lock(&self.0)
            .iter()
            .map(|sealed| sealed.record.type_)
            .collect()
    }
}

/// An auditor on `clock` whose run has begun, and the sink that keeps what it records.
#[must_use]
pub fn recorded(clock: Arc<dyn Clock>) -> (Arc<Auditor>, Arc<RecordedAudit>) {
    let sink = Arc::new(RecordedAudit::default());
    let auditor = Auditor::new(origin(), clock, vec![sink.clone()]);
    auditor.begin();
    (Arc::new(auditor), sink)
}

impl AuditSink for RecordedAudit {
    fn send(&self, sealed: &Sealed) {
        lock(&self.0).push(sealed.clone());
    }

    fn flush(&self, _: Duration) {}
}

/// A telemetry that keeps the spans it is sent.
#[derive(Debug, Default)]
pub struct RecordedTelemetry(Mutex<Vec<Span>>);

impl RecordedTelemetry {
    /// The spans it was sent, in order.
    #[must_use]
    pub fn spans(&self) -> Vec<Span> {
        lock(&self.0).clone()
    }
}

impl Telemetry for RecordedTelemetry {
    fn span(&self, span: Span) {
        lock(&self.0).push(span);
    }
}

/// A desk's runtime on a test computer.
#[must_use]
pub fn origin() -> Origin {
    Origin {
        service: AuditService {
            name: AuditServiceName::QordiaRuntime,
            version: "0.0.0".to_owned(),
        },
        machine: AuditMachine {
            name: "TEST-PC".to_owned(),
            os: Some("Windows 11".to_owned()),
        },
        account: Some("ACME\\tester".to_owned()),
    }
}

/// The record of a sign-out at `millis` after the epoch.
#[must_use]
pub fn record_at(millis: u64) -> AuditRecord {
    record(
        &origin(),
        &Context::default(),
        Timestamp::from_millis(millis),
        &Event::SignedOut,
    )
}

/// What the events of [`one_of_each`] are about.
#[derive(Debug)]
pub struct About {
    url: Url,
    policy: AuditPolicy,
    package: ModuleSource,
    folder: ModuleSource,
    app: AppId,
    instance: InstanceId,
    approval: ApprovalId,
    program: AuditProgram,
}

/// The blotter, and an instance of it.
#[must_use]
pub fn app() -> Option<(AppId, InstanceId)> {
    let app = AppId::parse("blotter").ok()?;
    let instance = InstanceId::parse("6f1c2b1e-8f43-4c1b-9d55-0a1b2c3d4e5f").ok()?;
    Some((app, instance))
}

/// What the events of [`one_of_each`] are about: a desk's manifest, a policy, two modules and the
/// blotter.
#[must_use]
pub fn about() -> Option<About> {
    let (app, instance) = app()?;
    Some(About {
        url: Url::parse("https://desks.acme.example/qordia.json").ok()?,
        policy: AuditPolicy {
            levels: vec![PolicyLevel::Machine],
            settings: vec!["DevToolsEnabled".to_owned()],
            issues: None,
        },
        package: ModuleSource::Package("@qordia/dock".to_owned()),
        folder: ModuleSource::Folder(Url::parse("file:///C:/mods/x/").ok()?),
        app,
        instance,
        approval: ApprovalId::parse("0b8f7a52-3c44-4f0e-8a51-1d2e3f405162").ok()?,
        program: AuditProgram {
            path: Some("C:/Program Files/Claude/claude.exe".to_owned()),
            through: Some("C:/Program Files/nodejs/node.exe".to_owned()),
        },
    })
}

/// One event of each type, failures refused or not allowed.
#[must_use]
pub fn one_of_each(about: &About) -> Vec<Event<'_>> {
    let About { url, policy, .. } = about;
    let refused = Failure {
        code: ErrorCode::PermissionDenied,
        reason: "not allowed",
    };
    let mut events = vec![
        Event::PolicyApplied {
            policy,
            refused: None,
        },
        Event::ManifestLoaded {
            url,
            signed_by: Some("desk-key"),
            kept_at: Some(Timestamp::EPOCH),
        },
        Event::ManifestRejected {
            url: Some(url),
            why: refused,
        },
        Event::ModuleLoaded {
            id: "qordia.dock",
            version: "1.0.0",
            from: &about.package,
        },
        Event::ModuleRejected {
            id: None,
            from: &about.folder,
            why: refused,
        },
        Event::ThemeLoaded {
            id: "acme.brand",
            version: "1.2.0",
            from: &about.package,
        },
        Event::ThemeRejected {
            id: None,
            from: None,
            why: refused,
        },
        Event::StringsLoaded {
            id: "acme.strings-fr",
            version: "1.0.0",
            from: &about.package,
        },
        Event::StringsRejected {
            id: None,
            from: &about.folder,
            why: refused,
        },
        Event::TeamLoaded { url },
        Event::TeamRejected { url, why: refused },
    ];
    events.extend(the_rest(about, refused));
    events.extend(of_an_approval(about).map(Event::Agent));
    events
}

fn the_rest<'a>(about: &'a About, refused: Failure<'a>) -> Vec<Event<'a>> {
    let (app, instance) = (&about.app, &about.instance);
    let place = Place {
        scope: DocumentScope::Team,
        kind: DocumentKind::Workspace,
        role: Some("trader"),
        key: "trading",
    };
    let mut rest = vec![
        Event::SignedIn,
        Event::SignedOut,
        Event::SessionLocked,
        Event::SessionExpired,
        Event::PermissionDenied {
            caller: Caller::App(app, instance),
            command: "apps.launch",
            needs: Some("apps.launch"),
            reason: "not granted",
        },
        Event::AppLaunched(app, instance, None),
        Event::AppClosed(app, instance, about.program.path.as_deref()),
        Event::AppRejected(app, "%ProgramFiles%/Acme/Risk/Risk.exe", refused),
        Event::WindowUnprotected(Caller::App(app, instance)),
        Event::PageFailed {
            whose: Caller::App(app, instance),
            reason: "the process that ran it ended",
        },
        Event::RuntimeRestarted(RuntimeFailure::Hung),
        Event::WorkspacePublished {
            name: "trading",
            role: Some("trader"),
        },
        Event::UpdateApplied {
            from: "0.4.0",
            to: "0.4.1",
        },
        Event::UpdateRejected {
            from: "0.4.0",
            to: "0.5.0",
            why: refused,
        },
        Event::StorageWritten(place),
        Event::StorageDeleted(place),
        Event::StorageRefused {
            place: Some(place),
            code: ErrorCode::PermissionDenied,
        },
    ];
    rest.extend(over_the_bridge(app, instance));
    rest.extend(of_an_agent(about, refused).into_iter().map(Event::Agent));
    rest
}

fn of_an_agent<'a>(about: &'a About, refused: Failure<'a>) -> Vec<AgentEvent<'a>> {
    let About {
        app,
        instance,
        program,
        ..
    } = about;
    let agent = Caller::App(app, instance);
    let context = Received {
        context_type: "fdc3.instrument",
        channel: Some("fdc3.channel.1"),
        from: "blotter",
    };
    let mut events = vec![
        AgentEvent::Connected {
            agent,
            program: Some(program),
        },
        AgentEvent::Stopped(agent),
        AgentEvent::Received { agent, context },
        AgentEvent::Rejected { app, why: refused },
    ];
    events.extend(uses(agent));
    events
}

/// What `agent` used: a tool of the desk, one of an MCP server, and a model.
fn uses(agent: Caller<'_>) -> [AgentEvent<'_>; 3] {
    let tool = ToolUse {
        name: "get_context",
        input_bytes: 40,
        output_bytes: 300,
        took: Duration::from_millis(12),
        approval: None,
        trace: TraceId::parse("0af7651916cd43dd8448eb211c80319c"),
        at: None,
    };
    let model = ModelUse {
        at: Reached {
            endpoint: "claude",
            status: Some(200),
        },
        name: Some("claude-opus-5-6"),
        took: Duration::from_secs(9),
        input_tokens: Some(1200),
        output_tokens: Some(340),
    };
    [
        AgentEvent::Called {
            agent,
            tool,
            failed: None,
        },
        AgentEvent::Called {
            agent,
            tool: ToolUse {
                name: "github__search_issues",
                at: Some(Reached {
                    endpoint: "github",
                    status: Some(200),
                }),
                ..tool
            },
            failed: None,
        },
        AgentEvent::ModelCalled {
            agent,
            model,
            failed: None,
        },
    ]
}

fn of_an_approval(about: &About) -> [AgentEvent<'_>; 3] {
    let app = &about.app;
    let asking = Asking {
        id: &about.approval,
        agent: Caller::App(app, &about.instance),
        tool: Some("open_app"),
        program: None,
    };
    [
        AgentEvent::Interrupted(app),
        AgentEvent::Asked(asking),
        AgentEvent::Answered(asking, ApprovalAnswer::AllowedOnce),
    ]
}

fn over_the_bridge<'a>(app: &'a AppId, instance: &'a InstanceId) -> [Event<'a>; 4] {
    [
        Event::BridgeConnected(Caller::App(app, instance)),
        Event::BridgeRejected {
            app: None,
            why: Failure {
                code: ErrorCode::Unauthenticated,
                reason: "bad token",
            },
        },
        Event::ExtensionFailed {
            id: "acme.pricer",
            reason: "it ended with exit code 1",
        },
        Event::ExtensionStopped("acme.pricer"),
    ]
}
