//! Machine policy as a desk starts: reading it, and what it lets the desk open and run.

use std::io::ErrorKind;
use std::path::Path;

use qordia_audit::{AgentEvent, Auditor, Event, Failure};
use qordia_core::{AppId, Classify, ErrorCode, Limit};
use qordia_manifest::{LocalMode, Manifest, ModuleSource, is_file_here};
use qordia_policy::{ModuleOrigin, NativeRules, Policies, PolicyError, PolicySource};
use qordia_types::audit_event_v1::AuditPolicy;
use semver::Version;
use url::Url;

use crate::files::{file_url, real_file_url};
use crate::load::{Fetch, LoadError, load_bytes};

/// Machine policy from `source`. What cannot be read is logged, and so is a computer that no
/// policy manages. [`admit_runtime`] then decides whether the runtime may start.
///
/// # Errors
///
/// [`PolicyError`] when policy is there but cannot be read.
pub fn read_policy(source: &impl PolicySource) -> Result<Policies, PolicyError> {
    let policies = Policies::parse(&source.read()?)?;
    for issue in policies.issues() {
        tracing::warn!(%issue, "machine policy has a setting that cannot be read");
    }
    if !policies.is_managed() {
        tracing::info!("no machine policy manages this computer");
    }
    Ok(policies)
}

/// The machine policy [`read_policy`] gave, if it lets a runtime at `version` start. `audit`
/// records the settings set, and why the runtime may not start if it may not.
///
/// # Errors
///
/// [`PolicyError`] when policy could not be read, or does not allow this version.
pub fn admit_runtime(
    read: Result<Policies, PolicyError>,
    version: &Version,
    audit: &Auditor,
) -> Result<Policies, PolicyError> {
    // No setting of policy that cannot be read applies.
    let none = || AuditPolicy {
        levels: Vec::new(),
        settings: Vec::new(),
        issues: None,
    };
    let policy = read.as_ref().map_or_else(|_| none(), Policies::audit);
    let admitted = read.and_then(|policies| policies.check_runtime(version).map(|()| policies));
    let refused = admitted.as_ref().err().map(|e| (e.code(), e.to_string()));
    let refused = refused.as_ref().map(|(code, reason)| Failure {
        code: *code,
        reason,
    });
    audit.record(&Event::PolicyApplied {
        policy: &policy,
        refused,
    });
    admitted
}

/// The `file:` URL of the manifest at `path`: its real path, with links followed, which policy
/// matches. Some volumes, such as RAM disks and some shared folders, cannot tell the real path:
/// there, the path as given, unless policy does not allow that place by itself.
pub(crate) fn local_url(path: &Path, policies: &Policies) -> Result<Url, LoadError> {
    let unreadable = |source| LoadError::Read {
        path: path.to_owned(),
        source,
    };
    let error = match real_file_url(path) {
        Ok(url) => return Ok(url),
        Err(error) if error.kind() == ErrorKind::NotFound => return Err(unreadable(error)),
        Err(error) => error,
    };
    let given = file_url(path).map_err(unreadable)?;
    if policies.wants_signature(&given) {
        return Err(unreadable(error));
    }
    Ok(given)
}

/// What the native apps of `manifest`'s desk may start, as `policies` say. The desk is on this computer if
/// its manifest is a file here and its real path is known: behind any other may be a shared folder.
#[must_use]
pub fn native_rules(manifest: &Manifest, policies: &Policies) -> NativeRules {
    let at = manifest.location();
    let real = || real_file_url(&at.to_file_path().ok()?).ok();
    policies.native_apps(is_file_here(at) && real().as_ref() == Some(at))
}

/// The signature beside the manifest at `manifest`, such as `qordia.json.jws`, or `None` when
/// there is none.
pub(crate) async fn signature(
    manifest: &Url,
    fetch: &impl Fetch,
) -> Result<Option<Vec<u8>>, LoadError> {
    let mut url = manifest.clone();
    url.set_path(&format!("{}.jws", manifest.path()));
    match load_bytes(&url, Limit::SignatureBytes.max(), fetch).await {
        Ok(loaded) => Ok(Some(loaded.body)),
        Err(error) if error.is_missing() => Ok(None),
        Err(error) => Err(error),
    }
}

/// Why a desk has no endpoint on the computer, for one from the network.
const KEPT_FROM: &str = "a desk from the network may not reach this computer's own services";

/// What is left out of a desk, each with why.
pub(crate) struct LeftOut {
    agents: Vec<(AppId, PolicyError)>,
    /// By their ids.
    endpoints: Vec<(String, String)>,
}

impl LeftOut {
    pub(crate) fn record(&self, audit: &Auditor) {
        for (app, error) in &self.agents {
            let reason = error.to_string();
            tracing::warn!(%app, reason, "policy leaves an agent out of the desk");
            let why = Failure {
                code: error.code(),
                reason: &reason,
            };
            audit.record(&Event::Agent(AgentEvent::Rejected { app, why }));
        }
        for (endpoint, reason) in &self.endpoints {
            tracing::warn!(%endpoint, reason, "an endpoint is left out of the desk");
            let why = Failure {
                code: ErrorCode::PermissionDenied,
                reason,
            };
            audit.record(&Event::Agent(AgentEvent::EndpointRejected {
                endpoint,
                why,
            }));
        }
    }
}

/// Narrows the desk of `manifest` to what policy allows it to keep, and where, to what policy
/// lets users take out of its windows, and to the agents and endpoints it may have.
pub(crate) fn admit(manifest: &mut Manifest, policies: &Policies) -> Result<LeftOut, PolicyError> {
    for remote in &manifest.state().remote {
        policies.check_state_service(&remote.url)?;
    }
    if policies.local_mode(manifest.state().local) == LocalMode::Memory {
        manifest.keep_in_memory();
    }
    if let Some(grace) = policies.offline_grace() {
        manifest.limit_offline(grace);
    }
    manifest.protect(policies.protection());
    let agents = manifest
        .apps()
        .iter()
        .filter(|app| app.record.agent.is_some());
    let refused =
        agents.filter_map(|app| Some((app.id.clone(), policies.check_agent(&app.id).err()?)));
    let agents: Vec<_> = refused.collect();
    manifest.leave_out(|app| agents.iter().any(|(id, _)| id == app));
    let endpoints = leave_out_endpoints(manifest, policies);
    Ok(LeftOut { agents, endpoints })
}

/// Leaves the endpoints off the desk of `manifest` that it may not have, and tells which and why.
fn leave_out_endpoints(manifest: &mut Manifest, policies: &Policies) -> Vec<(String, String)> {
    let refused = manifest.endpoints().iter().filter_map(|endpoint| {
        let why = if manifest.is_kept_from(endpoint) {
            KEPT_FROM.to_owned()
        } else {
            policies
                .check_agent_endpoint(&endpoint.url)
                .err()?
                .to_string()
        };
        Some((endpoint.id.clone(), why))
    });
    let refused: Vec<_> = refused.collect();
    manifest.leave_out_endpoints(|id| refused.iter().any(|(refused, _)| refused == id));
    refused
}

/// Where the module listed as `source`, found in `folder`, comes from: a folder among the
/// runtime's own modules in `own` is one of them, and a pinned module comes from its `.tgz`
/// wherever it is unpacked.
pub(crate) fn origin<'a>(
    source: &'a ModuleSource,
    folder: &'a Url,
    own: Option<&Path>,
) -> ModuleOrigin<'a> {
    let own = own.and_then(|own| Url::from_directory_path(own).ok());
    match source {
        ModuleSource::Pinned { tarball, .. } => ModuleOrigin::Pinned(tarball),
        _ if own.is_some_and(|own| qordia_manifest::inside(&own, folder)) => ModuleOrigin::Own,
        ModuleSource::Remote(_) => ModuleOrigin::Remote(folder),
        ModuleSource::Folder(_) => ModuleOrigin::Folder,
        ModuleSource::Package(_) => ModuleOrigin::Package,
    }
}
