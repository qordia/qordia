//! The desk once it runs: its ports built from the adapters, the runtime injected with them, and
//! the threads that keep it up.

use std::error::Error;
use std::io;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, sync_channel};
use std::thread;

use qordia_adapter_http::{HttpIdp, HttpStateService, Network, SystemBrowser};
use qordia_adapter_keyring::OsKeyring;
use qordia_adapter_sqlite::SqliteStore;
use qordia_adapter_tauri::{
    OsNotifier, OsPresence, OsRandom, SystemClock, SystemLookReader, TauriWindowHost, grant,
    hotkeys, manage_pages, system_locale, tray, webview_crash_reports,
};
use qordia_audit::Auditor;
use qordia_auth::Report;
use qordia_core::Limit;
use qordia_manifest::{LocalMode, Manifest};
use qordia_modules::Registry;
use qordia_policy::TelemetryPolicy;
use qordia_runtime::{Ports, Runtime, StateSync, store_key};
use qordia_strings::Strings;
use qordia_theme::ThemeStack;
use tauri::image::Image;
use tauri::{App, Manager};
use url::Url;

use crate::folders::Kept;
use crate::{audit, crashes, diagnostics};

/// A desk with its manifest and modules loaded, ready to start.
pub(crate) struct Desk {
    pub(crate) manifest: Manifest,
    pub(crate) modules: Registry,
    /// The modules, and the theme, left out, to tell the user of.
    pub(crate) left_out: Vec<String>,
    /// The desk's theme, unless it has Qordia's default.
    pub(crate) theme: Option<ThemeStack>,
    /// The strings of its theme and string packages.
    pub(crate) strings: Strings,
    pub(crate) icon: Option<Image<'static>>,
    pub(crate) network: Network,
    /// The keyring, which keeps the user's tokens and the tokens of module registries.
    pub(crate) secrets: Arc<OsKeyring>,
    /// Started by a developer, with dev tools.
    pub(crate) dev: bool,
    /// Whether policy lets pages sign in with the Windows account.
    pub(crate) single_sign_on: bool,
    /// No policy manages the computer, which the tray says.
    pub(crate) unmanaged: bool,
    /// Records what IT may have to account for.
    pub(crate) audit: Arc<Auditor>,
    /// What telemetry policy wants, if any.
    pub(crate) telemetry: Option<TelemetryPolicy>,
    /// What the runtime keeps on this computer: its logs, audit files and crash dumps.
    pub(crate) kept: Kept,
    /// Where crash dumps go: `CrashReportUrl`, if policy sets it.
    pub(crate) crash_reports: Option<Url>,
}

/// Starts `desk`'s runtime in `app`, with the threads that keep it up.
pub(crate) fn setup(app: &mut App, desk: Desk) -> Result<(), Box<dyn Error>> {
    let (ports, dues, reported) = ports(app, &desk)?;
    let runtime = Runtime::new(desk.manifest, desk.modules, ports)
        .with_dev(desk.dev)
        .with_own_icon(desk.icon.is_some())
        .with_unmanaged(desk.unmanaged)
        .with_strings(desk.strings, system_locale());
    let runtime = Arc::new(match desk.theme {
        Some(theme) => runtime.with_theme(theme),
        None => runtime,
    });
    grant(app, &runtime.access(), &runtime.module_access())?;
    app.manage(Arc::clone(&runtime));
    let (origin, keyring) = (desk.audit.origin(), &desk.secrets);
    let telemetry = desk.telemetry.as_ref();
    let metrics =
        telemetry.and_then(|it| audit::metrics(&runtime, it, origin, &desk.network, keyring));
    app.manage(metrics);
    let reports = webview_crash_reports(app.handle());
    if let Some(crashes) = desk.kept.crashes() {
        crashes::send(
            app.handle(),
            crashes,
            reports.clone(),
            desk.crash_reports,
            &desk.network,
            keyring,
        );
    }
    let kept = desk.kept;
    let diagnose = move |runtime: &Runtime| {
        diagnostics::to_downloads(&kept, reports.as_deref(), runtime);
    };
    tray(app, desk.icon, diagnose)?;
    #[cfg(any(windows, target_os = "linux"))]
    register_link_scheme(app);
    runtime.left_out(&desk.left_out);
    runtime.start();
    keep_up(runtime, dues, reported)?;
    Ok(())
}

/// A runtime's ports, with where it hears that a sync is due and what sign-in reported.
type Wired = (Ports, Receiver<()>, Receiver<Report>);

/// The ports of `desk`'s runtime in `app`.
fn ports(app: &mut App, desk: &Desk) -> Result<Wired, Box<dyn Error>> {
    let pages = manage_pages(app);
    let (reports, reported) = sync_channel(Limit::QueueDepth.max());
    let tasks = tauri::async_runtime::handle().inner().clone();
    let random = Arc::new(OsRandom::default());
    let state = match desk.manifest.state().local {
        LocalMode::Cache => {
            // Not the roaming folder, as Windows copies that to the user's other computers.
            let path = app.path().app_local_data_dir()?.join("state.db");
            let key = store_key(desk.manifest.desk_id(), &*desk.secrets, &*random);
            SqliteStore::open(&path, key)?
        }
        LocalMode::Memory => SqliteStore::in_memory()?,
    };
    let remote = desk.manifest.state().remote.as_ref();
    let service = remote
        .map(|remote| HttpStateService::new(&desk.network, remote.url.clone(), tasks.clone()));
    let service = service.transpose()?;
    let (due, dues) = sync_channel(1);
    let telemetry = desk.telemetry.as_ref();
    let spans = telemetry.and_then(|it| audit::spans(it, &desk.network, &desk.secrets));
    let ports = Ports {
        host: Arc::new(TauriWindowHost::new(app.handle().clone())),
        ids: random.clone(),
        events: pages.clone(),
        notifier: Arc::new(notifier(app)),
        hotkeys: hotkeys(app.handle()),
        transport: pages,
        clock: Arc::new(SystemClock),
        idp: Arc::new(HttpIdp::new(&desk.network, tasks.clone(), reports.clone())?),
        browser: Arc::new(SystemBrowser::new(tasks, reports)),
        secrets: desk.secrets.clone(),
        presence: Arc::new(OsPresence),
        entropy: random,
        state: Arc::new(state),
        sync: service.map(|service| StateSync {
            service: Arc::new(service),
            due,
        }),
        audit: Arc::clone(&desk.audit),
        telemetry: spans,
        appearance: Arc::new(SystemLookReader),
    };
    Ok((ports, dues, reported))
}

/// The notifier of `app`, whose toasts show the icon of its windows: the desk's, its theme's or
/// the runtime's.
fn notifier(app: &App) -> OsNotifier {
    let folder = app.path().app_local_data_dir().ok();
    OsNotifier::new(&app.config().identifier).with_logo(app.default_window_icon(), folder)
}

/// Has `runtime` sync each time it is `due`, and hear what sign-in `reported`, on threads of
/// their own.
fn keep_up(runtime: Arc<Runtime>, due: Receiver<()>, reported: Receiver<Report>) -> io::Result<()> {
    let syncing = Arc::clone(&runtime);
    let thread = thread::Builder::new().name("qordia-sync".to_owned());
    thread.spawn(move || syncing.keep_synced(&due))?;
    let hearing = move || {
        for report in reported {
            runtime.on_auth_report(report);
        }
    };
    let thread = thread::Builder::new().name("qordia-sign-in".to_owned());
    thread.spawn(hearing)?;
    Ok(())
}

/// Points `qordia://` links at this binary. macOS registers schemes when the app is
/// installed (M9), not at run time.
#[cfg(any(windows, target_os = "linux"))]
fn register_link_scheme(app: &App) {
    use tauri_plugin_deep_link::DeepLinkExt;
    if let Err(error) = app.deep_link().register_all() {
        tracing::warn!(%error, "cannot register qordia:// links");
    }
}
