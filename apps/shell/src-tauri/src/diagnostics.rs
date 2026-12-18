//! Diagnostics: one zip of the runtime's versions, policy, the desk's manifest, its latest logs and
//! audit files, and the list of its crash dumps, for `--diagnostics <file>` or the tray.

use std::io;
use std::path::Path;
use std::process::ExitCode;

use qordia_adapter_audit::{Diagnostics, LocalFolder, write_diagnostics};
use qordia_adapter_http::{FETCH_TIMEOUT, HttpFetch, Network, SystemClock};
use qordia_adapter_policy::StoredPolicy;
use qordia_adapter_tauri::tell;
use qordia_core::Clock;
use qordia_policy::PolicySource;
use qordia_runtime::{OwnText, Runtime, diagnostics_file, manifest_bytes, read_policy};
use serde_json::json;

use crate::{audit, find_manifest};

/// Writes diagnostics of what the runtime `kept`, if `args` ask for them with `--diagnostics
/// <file>`, instead of opening a desk, with the manifest the desk would open, which may be in the
/// folder `installed`. It says where they are, or what went wrong, on stderr, and in a dialog only
/// when there is no stderr, so that a script that reads stderr is not held up.
pub(crate) fn when_asked(
    kept: &LocalFolder,
    args: &[String],
    installed: Option<&Path>,
) -> Option<ExitCode> {
    let told = match diagnostics_file(args) {
        Ok(to) => {
            let to = to?;
            let manifest = flag_manifest(args, installed);
            let manifest = manifest.as_deref().map_err(String::clone);
            let written = write(kept, manifest, None, &to);
            told(written, &to, |values| {
                OwnText::DiagnosticsAt.in_english(values)
            })
        }
        Err(error) => Err(error.to_string()),
    };
    let (Ok(message) | Err(message)) = &told;
    eprintln!("qordia: {message}");
    if no_stderr() {
        tell(&told);
    }
    Some(if told.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// Writes the diagnostics of the desk `runtime` runs, with the dumps of its webviews that WebView2
/// keeps in `reports`, into the user's Downloads folder, and tells the user where, in their
/// locale.
pub(crate) fn to_downloads(kept: &LocalFolder, reports: Option<&Path>, runtime: &Runtime) {
    let Some(downloads) = dirs::download_dir() else {
        tell(&Err(
            "cannot find the Downloads folder to put diagnostics in".to_owned(),
        ));
        return;
    };
    let name = format!("qordia-diagnostics-{}.zip", SystemClock.now().to_compact());
    let to = downloads.join(name);
    let written = write(kept, Ok(runtime.manifest().source()), reports, &to);
    tell(&told(written, &to, |values| {
        runtime.own_text(OwnText::DiagnosticsAt, values)
    }));
}

/// What to tell the user of diagnostics `written` to `to`, or not, saying where they are in
/// `words`.
fn told(
    written: io::Result<()>,
    to: &Path,
    words: impl FnOnce(&[(&str, &str)]) -> String,
) -> Result<String, String> {
    let to = to.display().to_string();
    match written {
        Ok(()) => Ok(words(&[("file", &to)])),
        Err(error) => Err(format!("cannot write diagnostics to {to}: {error}")),
    }
}

/// Writes the diagnostics of what the runtime `kept` to `to`, with `manifest`, or why there is
/// none, and the dumps that WebView2 keeps in `reports`.
fn write(
    kept: &LocalFolder,
    manifest: Result<&[u8], String>,
    reports: Option<&Path>,
    to: &Path,
) -> io::Result<()> {
    let policy = StoredPolicy::for_this_computer().read();
    let policy = policy.map(|read| json!({ "machine": read.machine, "user": read.user }));
    let (logs, audit, crashes) = (kept.logs(), kept.audit(), kept.crashes());
    let diagnostics = Diagnostics {
        versions: &audit::heartbeat(&kept.version),
        policy: policy.map_err(|error| error.to_string()),
        manifest,
        logs: logs.as_deref(),
        audit: audit.as_deref(),
        crashes: crashes.as_ref(),
        webview_crashes: reports,
    };
    write_diagnostics(to, diagnostics)
}

/// The bytes of the manifest `args` name, or else the one in `installed`, read as a desk reads them
/// from where policy lets one open, or why there are none.
fn flag_manifest(args: &[String], installed: Option<&Path>) -> Result<Vec<u8>, String> {
    let policies = read_policy(&StoredPolicy::for_this_computer());
    let policies =
        policies.map_err(|error| format!("not read, as policy is not valid: {error}"))?;
    let source = find_manifest(args, installed)?;
    let network = Network::with_policies(&policies).map_err(|e| e.to_string())?;
    let fetch = HttpFetch::new(&network, FETCH_TIMEOUT).map_err(|e| e.to_string())?;
    let read = tauri::async_runtime::block_on(manifest_bytes(&source, &policies, &fetch));
    read.map_err(|error| error.to_string())
}

/// Whether the runtime has no stderr, as a release build on Windows, which is no console program,
/// has none when started from Explorer, `start` or `Start-Process` without a redirect.
fn no_stderr() -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        std::io::stderr().as_raw_handle().is_null()
    }
    #[cfg(not(windows))]
    {
        false
    }
}
