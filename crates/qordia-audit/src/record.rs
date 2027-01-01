//! The record an event makes. Only a reason is free text, and it is redacted; every other field
//! is a name, an id or a URL without its secrets, so a record cannot carry a token, a context or
//! a document.

use qordia_core::{AppId, ApprovalId, InstanceId, Limit, Timestamp, redact};
use qordia_manifest::ModuleSource;
use qordia_types::audit_event_v1::{
    ApprovalAnswer, AuditApp, AuditApproval, AuditContext, AuditDesk, AuditEndpoint, AuditMachine,
    AuditManifest, AuditModel, AuditModule, AuditOutcome, AuditPermission, AuditProgram,
    AuditRecord, AuditService, AuditStorage, AuditTeam, AuditTool, AuditUpdate, AuditUser,
    AuditWorkspace,
};
use url::Url;

use crate::agents::{AgentEvent, Asking, ModelUse, Reached, Received, ToolUse};
use crate::event::{Caller, Event, Place};

/// The program that records, and the computer and account it runs on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    /// The program and its version.
    pub service: AuditService,
    /// The computer.
    pub machine: AuditMachine,
    /// The operating system account it runs as, such as `ACME\jdoe`: desks only.
    pub account: Option<String>,
}

/// Who signed in to the desk, as their identity provider names them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    /// The provider (`iss`).
    pub issuer: String,
    /// The provider's id for the user (`sub`).
    pub id: String,
}

/// What the records of a desk share once it is known: the desk, and who signed in to it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Context {
    /// The desk.
    pub desk: Option<AuditDesk>,
    /// Who signed in, while someone is.
    pub user: Option<Identity>,
}

/// The record of `event`, which happened at `time`, unsealed.
#[must_use]
pub fn record(
    origin: &Origin,
    context: &Context,
    time: Timestamp,
    event: &Event<'_>,
) -> AuditRecord {
    let mut record = AuditRecord {
        time: time.to_iso8601(),
        type_: event.kind(),
        outcome: AuditOutcome::Success,
        code: None,
        count: None,
        reason: None,
        service: origin.service.clone(),
        machine: origin.machine.clone(),
        user: user(origin, context),
        desk: context.desk.clone(),
        app: None,
        module: None,
        theme: None,
        strings: None,
        team: None,
        manifest: None,
        permission: None,
        tool: None,
        program: None,
        endpoint: None,
        model: None,
        approval: None,
        context: None,
        policy: None,
        workspace: None,
        update: None,
        storage: None,
        hash: None,
        prev: None,
        seq: None,
    };
    fill(&mut record, event);
    if let Some((code, reason)) = event.failure() {
        record.outcome = AuditOutcome::Failure;
        record.code = Some(code);
        record.reason = reason.map(|reason| Limit::ErrorMessageChars.cut(&redact(reason)));
    }
    record
}

fn user(origin: &Origin, context: &Context) -> Option<AuditUser> {
    let signed_in = context.user.as_ref();
    if origin.account.is_none() && signed_in.is_none() {
        return None;
    }
    Some(AuditUser {
        account: origin.account.clone(),
        id: signed_in.map(|user| user.id.clone()),
        issuer: signed_in.map(|user| user.issuer.clone()),
    })
}

/// Fills in what `event` is about.
fn fill(record: &mut AuditRecord, event: &Event<'_>) {
    match *event {
        Event::PolicyApplied { policy, .. } => record.policy = Some(policy.clone()),
        Event::ManifestLoaded { .. } | Event::ManifestRejected { .. } => {
            record.manifest = manifest(event);
        }
        Event::ModuleLoaded { id, version, from } => {
            record.module = Some(module(Some(id), Some(version), Some(from)));
        }
        Event::ModuleRejected { id, from, .. } => {
            record.module = Some(module(id, None, Some(from)));
        }
        Event::ExtensionFailed { id, .. } | Event::ExtensionStopped(id) => {
            caller(record, Caller::Module(id));
        }
        Event::ThemeLoaded { id, version, from } => {
            record.theme = Some(module(Some(id), Some(version), Some(from)));
        }
        // With no package, it is about the manifest's own tokens, which the reason names.
        Event::ThemeRejected { id, from, .. } => {
            record.theme = from.map(|from| module(id, None, Some(from)));
        }
        Event::StringsLoaded { id, version, from } => {
            record.strings = Some(module(Some(id), Some(version), Some(from)));
        }
        Event::StringsRejected { id, from, .. } => {
            record.strings = Some(module(id, None, Some(from)));
        }
        Event::TeamLoaded { url } | Event::TeamRejected { url, .. } => {
            record.team = Some(team(url));
        }
        Event::PermissionDenied {
            caller,
            command,
            needs,
            ..
        } => refused_call(record, caller, command, needs),
        Event::WindowUnprotected(whose)
        | Event::PageFailed { whose, .. }
        | Event::BridgeConnected(whose) => caller(record, whose),
        Event::AppLaunched(app, instance, path) | Event::AppClosed(app, instance, path) => {
            of_app(record, app, Some(instance), path);
        }
        Event::AppRejected(app, path, _) => of_app(record, app, None, Some(path)),
        Event::Agent(event) => agent(record, event),
        Event::BridgeRejected { app, .. } => record.app = app.map(|app| app_of(app, None)),
        Event::WorkspacePublished { name, role } => {
            record.workspace = Some(workspace(name, role));
        }
        Event::UpdateApplied { from, to } | Event::UpdateRejected { from, to, .. } => {
            record.update = Some(update(from, to));
        }
        Event::StorageWritten(place) | Event::StorageDeleted(place) => {
            record.storage = Some(storage(place));
        }
        Event::StorageRefused { place, .. } => record.storage = place.map(storage),
        Event::SignedIn
        | Event::SignedOut
        | Event::SessionLocked
        | Event::SessionExpired
        | Event::RuntimeRestarted(_) => {}
    }
}

/// About `instance` of `app`, or none of it, whose program is at `path` if it is a native app.
fn of_app(
    record: &mut AuditRecord,
    app: &AppId,
    instance: Option<&InstanceId>,
    path: Option<&str>,
) {
    record.app = Some(app_of(app, instance));
    record.program = path.map(|path| AuditProgram {
        path: Some(path.to_owned()),
        through: None,
    });
}

fn agent(record: &mut AuditRecord, event: AgentEvent<'_>) {
    match event {
        AgentEvent::Connected { agent, program } => {
            caller(record, agent);
            record.program = program.cloned();
        }
        AgentEvent::Stopped(agent) => caller(record, agent),
        AgentEvent::Called { agent, tool, .. } | AgentEvent::OverLimit { agent, tool, .. } => {
            caller(record, agent);
            record.tool = Some(tool_use(tool));
            record.endpoint = tool.at.map(reached);
            record.approval = tool.approval.map(|id| approval(id, None));
        }
        AgentEvent::ModelCalled { agent, model, .. } => {
            caller(record, agent);
            record.endpoint = Some(reached(model.at));
            record.model = Some(model_use(model));
        }
        AgentEvent::Received { agent, context } => {
            caller(record, agent);
            record.context = Some(received(context));
        }
        AgentEvent::Rejected { app, .. } | AgentEvent::Interrupted(app) => {
            record.app = Some(app_of(app, None));
        }
        AgentEvent::EndpointRejected { endpoint, .. } => {
            record.endpoint = Some(reached(Reached {
                endpoint,
                status: None,
            }));
        }
        AgentEvent::Asked(asking) => asked(record, asking, None),
        AgentEvent::Answered(asking, answer) => asked(record, asking, Some(answer)),
    }
}

fn asked(record: &mut AuditRecord, asking: Asking<'_>, answer: Option<ApprovalAnswer>) {
    caller(record, asking.agent);
    record.tool = asking.tool.map(|name| AuditTool {
        name: name.to_owned(),
        input_bytes: None,
        output_bytes: None,
        duration_ms: None,
        trace_id: None,
    });
    record.program = asking.program.cloned();
    record.approval = Some(approval(asking.id, answer));
}

fn approval(id: &ApprovalId, answer: Option<ApprovalAnswer>) -> AuditApproval {
    AuditApproval {
        id: id.to_string(),
        answer,
    }
}

fn caller(record: &mut AuditRecord, caller: Caller<'_>) {
    match caller {
        Caller::App(app, instance) => record.app = Some(app_of(app, Some(instance))),
        Caller::Module(id) => record.module = Some(module(Some(id), None, None)),
    }
}

fn refused_call(record: &mut AuditRecord, by: Caller<'_>, command: &str, needs: Option<&str>) {
    caller(record, by);
    record.permission = Some(AuditPermission {
        command: Some(command.to_owned()),
        needs: needs.map(str::to_owned),
    });
}

/// The manifest that `event` is about, if it names one.
fn manifest(event: &Event<'_>) -> Option<AuditManifest> {
    let (url, signed_by, kept_at) = match *event {
        Event::ManifestLoaded {
            url,
            signed_by,
            kept_at,
        } => (url, signed_by, kept_at),
        Event::ManifestRejected { url, .. } => (url?, None, None),
        _ => return None,
    };
    Some(AuditManifest {
        url: Some(bare(url)),
        signed_by: signed_by.map(str::to_owned),
        kept_at: kept_at.map(Timestamp::to_iso8601),
    })
}

fn module(id: Option<&str>, version: Option<&str>, from: Option<&ModuleSource>) -> AuditModule {
    AuditModule {
        id: id.map(str::to_owned),
        version: version.map(str::to_owned),
        from: from.map(|from| match from {
            ModuleSource::Package(name) => name.clone(),
            ModuleSource::Folder(url) | ModuleSource::Remote(url) => bare(url),
            ModuleSource::Pinned { tarball, .. } => bare(tarball),
        }),
    }
}

fn app_of(app: &AppId, instance: Option<&InstanceId>) -> AuditApp {
    AuditApp {
        id: app.to_string(),
        instance: instance.map(ToString::to_string),
    }
}

fn tool_use(tool: ToolUse<'_>) -> AuditTool {
    AuditTool {
        name: tool.name.to_owned(),
        input_bytes: Some(whole(tool.input_bytes)),
        output_bytes: Some(whole(tool.output_bytes)),
        duration_ms: Some(whole(tool.took.as_millis())),
        trace_id: tool.trace.map(|trace| trace.to_string()),
    }
}

fn reached(at: Reached<'_>) -> AuditEndpoint {
    AuditEndpoint {
        id: at.endpoint.to_owned(),
        status: at.status.map(u64::from),
    }
}

fn model_use(model: ModelUse<'_>) -> AuditModel {
    AuditModel {
        name: model.name.map(str::to_owned),
        input_tokens: model.input_tokens,
        output_tokens: model.output_tokens,
        duration_ms: whole(model.took.as_millis()),
    }
}

fn whole(number: impl TryInto<u64>) -> u64 {
    number.try_into().unwrap_or(u64::MAX)
}

fn received(context: Received<'_>) -> AuditContext {
    AuditContext {
        type_: context.context_type.to_owned(),
        channel: context.channel.map(str::to_owned),
        from: context.from.to_owned(),
    }
}

fn workspace(name: &str, role: Option<&str>) -> AuditWorkspace {
    AuditWorkspace {
        name: name.to_owned(),
        role: role.map(str::to_owned),
    }
}

fn team(url: &Url) -> AuditTeam {
    AuditTeam {
        url: Some(bare(url)),
    }
}

fn update(from: &str, to: &str) -> AuditUpdate {
    let (from, to) = (Some(from.to_owned()), Some(to.to_owned()));
    AuditUpdate { from, to }
}

fn storage(place: Place<'_>) -> AuditStorage {
    AuditStorage {
        scope: Some(place.scope),
        kind: Some(place.kind),
        role: place.role.map(str::to_owned),
        key: Some(place.key.to_owned()),
    }
}

/// `url` without its user, password, query and fragment, where secrets go.
#[must_use]
pub fn bare(url: &Url) -> String {
    let mut bare = url.clone();
    // A URL that cannot have a user, such as a `file:` one, has none to remove.
    bare.set_username("").ok();
    bare.set_password(None).ok();
    bare.set_query(None);
    bare.set_fragment(None);
    bare.into()
}
