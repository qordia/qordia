//! What one level of policy sets. Each setting is read by its name, on its own, so that a value
//! that cannot be read leaves the others as they are.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use qordia_manifest::{Issues, LocalMode};
use qordia_modules::{Lock, ModuleId};
use qordia_types::manifest_v1::ClipboardReach;
use qordia_windows::Protection;
use serde_json::Value;
use url::Url;
use x509_cert::Certificate;
use x509_cert::der::Decode;

use crate::agents::Agents;
use crate::error::{Level, PolicyError};
use crate::jws::SigningKey;
use crate::native::NativeApps;
use crate::prefix::Prefix;
use crate::reader::Reader;
use crate::telemetry::{AuditDestination, TelemetryMode};
use crate::updates::Runtimes;

pub(crate) const URL_FIX: &str =
    "give full URLs, such as https://desks.acme.example/, and end a folder with /";

/// An entry of `AllowedModules`.
#[derive(Clone, Debug)]
pub(crate) enum ModulePattern {
    /// One module.
    Id(ModuleId),
    /// `acme.*`: every module whose id starts with `acme.`.
    Under(ModuleId),
}

impl ModulePattern {
    fn parse(raw: &str) -> Result<Self, String> {
        match raw.strip_suffix(".*") {
            Some(prefix) => ModuleId::parse(prefix).map(Self::Under),
            None => ModuleId::parse(raw).map(Self::Id),
        }
    }

    /// Whether it names the module `id`.
    pub(crate) fn names(&self, id: &ModuleId) -> bool {
        match self {
            Self::Id(named) => named == id,
            Self::Under(prefix) => prefix.owns(id.as_str()),
        }
    }
}

/// What one level sets. A list it leaves out is `None`, which allows everything.
#[derive(Clone, Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a setting of its own"
)]
pub(crate) struct Settings {
    pub(crate) level: Level,
    pub(crate) manifest_urls: Option<Vec<Prefix>>,
    pub(crate) signing_keys: Vec<SigningKey>,
    pub(crate) require_signed: bool,
    pub(crate) runtimes: Runtimes,
    pub(crate) dev_tools: bool,
    pub(crate) modules: Option<Vec<ModulePattern>>,
    pub(crate) registries: Option<Vec<Prefix>>,
    pub(crate) require_integrity: bool,
    pub(crate) bridge: bool,
    pub(crate) agents: Agents,
    pub(crate) native_apps: NativeApps,
    /// Whether pages sign in with the Windows account. Only the computer's policy sets it.
    pub(crate) single_sign_on: bool,
    /// The most a desk may keep on disk.
    pub(crate) local_mode: LocalMode,
    /// What users may take out of windows.
    pub(crate) protection: Protection,
    pub(crate) state_services: Option<Vec<Prefix>>,
    /// Certificates, as DER, that the runtime trusts as roots. Only the computer's policy sets
    /// them, as it does `client_issuers`.
    pub(crate) custom_cas: Vec<Vec<u8>>,
    /// Parts of the names of the issuers whose client certificates the runtime may present.
    pub(crate) client_issuers: Vec<String>,
    /// How long a desk keeps working without hearing from its identity provider, in minutes.
    pub(crate) offline_grace: Option<u32>,
    pub(crate) telemetry_mode: Option<TelemetryMode>,
    /// Only the computer's policy sets these three, as it does `custom_cas`.
    pub(crate) telemetry_endpoint: Option<Url>,
    pub(crate) audit_destinations: Vec<AuditDestination>,
    pub(crate) crash_report_url: Option<Url>,
    pub(crate) locks: Vec<Lock>,
}

const MODULES_FIX: &str = "give module ids, such as acme.audit, or prefixes, such as acme.*";

impl Settings {
    /// The settings `level` sets in `policy`, a JSON object.
    pub(crate) fn read(
        level: Level,
        policy: &Value,
        issues: &mut Issues,
    ) -> Result<Self, PolicyError> {
        let Value::Object(map) = policy else {
            let reason = "it is not a JSON object of settings".to_owned();
            return Err(PolicyError::Unreadable { level, reason });
        };
        let mut reader = Reader { level, map, issues };
        let keys_fix = "paste the line `qordia manifest keygen` prints";
        let ca_fix = "paste the certificate's base64, the body of its PEM file, on one line";
        let issuer_fix = "give a part of the issuer's name, such as Acme Issuing CA";
        let sink_fix = "give a URL such as syslog+tls://siem.acme.example:6514";
        Ok(Self {
            level,
            manifest_urls: reader.list("AllowedManifestUrls", Prefix::parse, URL_FIX),
            signing_keys: reader
                .list("ManifestSigningKeys", SigningKey::parse, keys_fix)
                .unwrap_or_default(),
            require_signed: reader.flag("RequireSignedManifest", true),
            runtimes: Runtimes::read(&mut reader),
            dev_tools: reader.flag("DevToolsEnabled", false),
            modules: reader.list("AllowedModules", ModulePattern::parse, MODULES_FIX),
            registries: reader.list("AllowedModuleRegistries", Prefix::parse, URL_FIX),
            require_integrity: reader.flag("RequireModuleIntegrity", true),
            bridge: reader.flag("BridgeEnabled", false),
            agents: Agents::read(&mut reader),
            native_apps: NativeApps::read(&mut reader),
            single_sign_on: reader.flag("WebViewSingleSignOn", false),
            local_mode: reader
                .choice(
                    "StateLocalMode",
                    (LocalMode::Memory, "memory"),
                    "cache or memory",
                )
                .unwrap_or(LocalMode::Cache),
            protection: Protection {
                capture: reader.allowance("DataProtectionCapture"),
                print: reader.allowance("DataProtectionPrint"),
                download: reader.allowance("DataProtectionDownload"),
                clipboard: reader
                    .choice(
                        "DataProtectionClipboard",
                        (ClipboardReach::Block, "block"),
                        "allow, desk, app or block",
                    )
                    .unwrap_or_default(),
            },
            state_services: reader.list("AllowedStateServices", Prefix::parse, URL_FIX),
            custom_cas: reader.list("CustomCAs", der, ca_fix).unwrap_or_default(),
            client_issuers: reader
                .list("ClientCertificateIssuers", issuer, issuer_fix)
                .unwrap_or_default(),
            offline_grace: reader.minutes("OfflineGraceMinutes"),
            telemetry_mode: reader.choice(
                "TelemetryMode",
                (TelemetryMode::Off, "off"),
                "off, heartbeat, metrics or full",
            ),
            telemetry_endpoint: reader.web("TelemetryEndpoint"),
            audit_destinations: reader.destinations(sink_fix),
            crash_report_url: reader.web("CrashReportUrl"),
            locks: reader.locks(),
        })
    }

    /// Reports the names `level` sets in `policy` that Qordia does not have, as many as there is
    /// room for.
    pub(crate) fn report_unknown(level: Level, policy: &Value, issues: &mut Issues) {
        if let Value::Object(map) = policy {
            Reader { level, map, issues }.report_unknown();
        }
    }
}

/// A certificate given as the base64 of its DER.
fn der(raw: &str) -> Result<Vec<u8>, String> {
    let der = STANDARD
        .decode(raw.trim())
        .map_err(|_| "it is not base64".to_owned())?;
    Certificate::from_der(&der).map_err(|_| "it is not a certificate".to_owned())?;
    Ok(der)
}

/// A part of an issuer's name.
fn issuer(raw: &str) -> Result<String, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("it is empty, which every issuer's name contains".to_owned());
    }
    Ok(raw.to_owned())
}
