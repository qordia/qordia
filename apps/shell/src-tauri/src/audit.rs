//! The auditor of a run and the places its records go, and the collector its spans and metrics go
//! to.

use std::sync::Arc;

use qordia_adapter_audit::{AuditFile, Processes, installation, origin, os};
use qordia_adapter_http::{
    Exporting, Network, Readings, SystemClock, audit_sinks, metrics_exporter, telemetry_exporter,
};
use qordia_adapter_keyring::OsKeyring;
use qordia_adapter_tauri::app_processes;
use qordia_audit::{AuditSink, Auditor, Heartbeat, ROUND, Telemetry};
use qordia_auth::SecretStore;
use qordia_core::{IdGen, Timestamp};
use qordia_policy::{Policies, TelemetryPolicy};
use qordia_runtime::Runtime;
use tauri::AppHandle;

use crate::folders::Kept;

/// The auditor of this run, which started at `start`. It writes the audit file, in the audit
/// folder the runtime `kept`, not a desk's, as policy may refuse a desk before it is known. It
/// also sends to the places `policies` name, over `network`, with the tokens `secrets` keep for
/// them: none if either is missing.
pub(crate) fn auditor(
    kept: &Kept,
    start: Timestamp,
    policies: Option<&Policies>,
    network: Option<&Network>,
    secrets: Option<&Arc<OsKeyring>>,
) -> Auditor {
    let clock = Arc::new(SystemClock);
    let mut sinks: Vec<Arc<dyn AuditSink>> = Vec::new();
    if let Some(folder) = kept.audit() {
        let file = AuditFile::new(folder, start, std::process::id());
        sinks.push(Arc::new(file));
    }
    if let (Some(policies), Some(network)) = (policies, network) {
        let destinations = policies.audit_destinations();
        sinks.extend(audit_sinks(&destinations, network, store(secrets).as_ref()));
    }
    Auditor::new(origin(&kept.version), clock, sinks)
}

/// Where the spans of the desk go, if `policy` wants traces: its collector, over `network`, with
/// the token `secrets` keep for it.
pub(crate) fn spans(
    policy: &TelemetryPolicy,
    network: &Network,
    secrets: &Arc<OsKeyring>,
) -> Option<Arc<dyn Telemetry>> {
    telemetry_exporter(policy, network, store(Some(secrets)).as_ref())
}

/// Sends the heartbeat of the desk that `runtime` runs on this installation, whose id is `kept`, or
/// made by `ids`, to the collector of `policy`, over `network`, with the token `secrets` keep for it.
/// If `policy` wants metrics, it sends the desk's readings and its processes' too, and those of each
/// app that `app` shows. It sends until the returned [`Exporting`] is dropped.
pub(crate) fn metrics(
    app: &AppHandle,
    runtime: &Arc<Runtime>,
    policy: &TelemetryPolicy,
    kept: &Kept,
    ids: &dyn IdGen,
    network: &Network,
    secrets: &Arc<OsKeyring>,
) -> Option<Exporting> {
    let nameless = |error: &_| tracing::warn!(%error, "the heartbeat names no installation");
    let id = kept
        .installation()
        .and_then(|file| installation(&file, ids).inspect_err(nameless).ok());
    let mut processes = Processes::new();
    let (reading, app) = (Arc::clone(runtime), app.clone());
    let readings = Readings {
        desk: runtime.manifest().desk_id().to_owned(),
        installation: id,
        heartbeat: heartbeat(&kept.version),
        sample: Box::new(move |at| {
            let mut metrics = reading.gauges(at);
            if let Some(processes) = processes.as_mut() {
                metrics.extend(processes.sample(at, &app_processes(&app)));
            }
            metrics
        }),
        clock: Arc::new(SystemClock),
        every: ROUND,
    };
    metrics_exporter(policy, network, store(Some(secrets)).as_ref(), readings)
}

/// The versions of the runtime at `version`, of the webview it runs pages in, and of the operating
/// system.
pub(crate) fn heartbeat(version: &str) -> Heartbeat {
    let webview = tauri::webview_version()
        .inspect_err(|error| tracing::warn!(%error, "cannot read the webview's version"))
        .ok();
    Heartbeat {
        version: version.to_owned(),
        webview,
        os: os(),
    }
}

/// `secrets` as the port the adapters take.
pub(crate) fn store(secrets: Option<&Arc<OsKeyring>>) -> Option<Arc<dyn SecretStore>> {
    secrets
        .cloned()
        .map(|keyring| keyring as Arc<dyn SecretStore>)
}
