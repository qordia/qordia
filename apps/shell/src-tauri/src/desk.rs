//! The desk once it runs: its ports built from the adapters, the runtime injected with them, and
//! the threads that keep it up.

use std::error::Error;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, sync_channel};
use std::thread;

use qordia_adapter_audit::LocalFolder;
use qordia_adapter_bridge::Launcher;
use qordia_adapter_http::{
    HttpIdp, HttpOutbound, HttpStateService, Network, SystemBrowser, SystemClock,
};
use qordia_adapter_keyring::OsKeyring;
use qordia_adapter_sqlite::SqliteStore;
use qordia_adapter_tauri::{
    ApprovalWindows, LoggedNotifier, OsNotifier, OsPresence, OsRandom, SystemLookReader,
    TauriWindowHost, grant, hotkeys, manage_pages, system_locale, tray, webview_crash_reports,
};
use qordia_audit::Auditor;
use qordia_auth::Report;
use qordia_core::Limit;
use qordia_manifest::{LocalMode, Manifest};
use qordia_modules::Registry;
use qordia_policy::Policies;
use qordia_runtime::{
    Installed, OutboundReport, Ports, RoleDefaults, Runtime, StateService, StateSync,
    SystemNotifier, native_rules, store_key,
};
use qordia_strings::Strings;
use qordia_theme::ThemeStack;
use tauri::image::Image;
use tauri::{App, Manager, async_runtime};

use crate::bridge::{Bridge, open_bridge};
use crate::icons::Icons;
use crate::{audit, crashes, diagnostics};

/// A desk with its manifest and modules loaded, ready to start.
pub(crate) struct Desk {
    pub(crate) manifest: Manifest,
    pub(crate) modules: Registry,
    /// The modules, and the theme, left out, to tell the user of.
    pub(crate) left_out: Vec<String>,
    /// The desk's theme, unless it has Qordia's default.
    pub(crate) theme: Option<ThemeStack>,
    /// The team's defaults for users with a role.
    pub(crate) team: RoleDefaults,
    /// The strings of its theme and string packages.
    pub(crate) strings: Strings,
    pub(crate) icons: Icons,
    pub(crate) network: Network,
    /// The keyring, which keeps the user's tokens and the tokens of module registries.
    pub(crate) secrets: Arc<OsKeyring>,
    /// Started by a developer, with dev tools.
    pub(crate) dev: bool,
    /// Started headless, by a script: its agent, bridge and extensions run, and it shows nothing.
    pub(crate) headless: bool,
    /// Opened from the copy kept of its manifest, as its server does not answer.
    pub(crate) offline: bool,
    /// Started by the launcher, installed so.
    pub(crate) from_launcher: Option<Installed>,
    pub(crate) policies: Policies,
    /// Records what IT may have to account for.
    pub(crate) audit: Arc<Auditor>,
    /// What the runtime keeps on this computer: its logs, audit files and crash dumps.
    pub(crate) kept: LocalFolder,
}

/// Starts `desk`'s runtime in `app`, with the threads that keep it up.
pub(crate) fn setup(app: &mut App, desk: Desk) -> Result<(), Box<dyn Error>> {
    let (ports, reports, bridge) = ports(app, &desk)?;
    let runtime = Runtime::new(desk.manifest, desk.modules, ports)
        .with_dev(desk.dev)
        .with_headless(desk.headless)
        .with_approvals(&desk.policies)
        .with_own_icon(desk.icons.desk.is_some())
        .with_category_icons(desk.icons.categories)
        .with_unmanaged(!desk.policies.is_managed())
        .with_team(desk.team)
        .with_strings(desk.strings, system_locale());
    let runtime = Arc::new(match desk.theme {
        Some(theme) => runtime.with_theme(theme),
        None => runtime,
    });
    grant(app, &runtime.access(), &runtime.module_access())?;
    app.manage(Arc::clone(&runtime));
    let policies = (&desk.policies, desk.from_launcher);
    let watched = (policies, &desk.kept, &desk.network, &desk.secrets);
    let health = report_health(app, &runtime, watched);
    let launched = desk.from_launcher.is_some();
    show_in_system(
        app,
        (desk.headless, launched),
        desk.icons.desk,
        desk.kept,
        health,
    )?;
    if desk.offline {
        runtime.opened_offline();
    }
    for reason in &desk.left_out {
        tracing::warn!(%reason, "a module is left out");
    }
    runtime.left_out(&desk.left_out);
    #[cfg(windows)]
    if let Some(after) = qordia_adapter_audit::restarted() {
        runtime.restarted(after);
    }
    runtime.start();
    match open_bridge(app, &runtime, bridge) {
        // A headless desk does nothing else.
        Err(error) if desk.headless => return Err(error.into()),
        Err(error) => tracing::error!(%error),
        Ok(()) => {}
    }
    keep_up(&runtime, reports)?;
    if let Some(installed) = desk.from_launcher {
        let running = app.package_info().version.clone();
        let uses = (&desk.policies, &desk.network, &desk.audit);
        crate::launcher::desk_up(installed, running, uses);
    }
    // A developer, or the script that runs a headless desk, starts it again themselves.
    #[cfg(windows)]
    if !desk.dev && !desk.headless {
        crate::watchdog::start(app.handle());
    }
    Ok(())
}

/// Has `app` export `runtime`'s metrics, and send its crash dumps, where `policies` say, with the
/// launcher installed so that started it, if one did, from what the runtime `kept`, over `network`,
/// with `keyring`. Gives the folder of its webviews' crash reports, if there is one.
fn report_health(
    app: &mut App,
    runtime: &Arc<Runtime>,
    (launched, kept, network, keyring): (
        (&Policies, Option<Installed>),
        &LocalFolder,
        &Network,
        &Arc<OsKeyring>,
    ),
) -> Option<PathBuf> {
    let random = OsRandom::default();
    let policies = launched.0;
    let metrics = audit::metrics(
        app.handle(),
        runtime,
        launched,
        kept,
        &random,
        network,
        keyring,
    );
    app.manage(metrics);
    let reports = webview_crash_reports(app.handle());
    if let Some(crashes) = kept.crashes() {
        let url = policies.crash_report_url().cloned();
        crashes::send(
            app.handle(),
            crashes,
            reports.clone(),
            url,
            network,
            keyring,
        );
    }
    reports
}

/// Adds the desk's tray, whose menu saves the diagnostics of the desk that keeps `kept` and has
/// its webviews' crash `reports` there, and points `qordia://` links at the desk, unless the
/// launcher that started it owns them. A `headless` desk shows nowhere, not even in the Dock.
fn show_in_system(
    app: &mut App,
    #[cfg_attr(
        target_os = "macos",
        expect(
            unused_variables,
            reason = "macOS registers links as Qordia is installed"
        )
    )]
    (headless, launched): (bool, bool),
    icon: Option<Image<'static>>,
    kept: LocalFolder,
    reports: Option<PathBuf>,
) -> tauri::Result<()> {
    if headless {
        #[cfg(target_os = "macos")]
        app.set_activation_policy(tauri::ActivationPolicy::Accessory);
        return Ok(());
    }
    let diagnose = move |runtime: &Runtime| {
        diagnostics::to_downloads(&kept, reports.as_deref(), runtime);
    };
    tray(app, icon, diagnose)?;
    #[cfg(any(windows, target_os = "linux"))]
    if !launched {
        register_link_scheme(app);
    }
    Ok(())
}

/// A runtime's ports, with what reports back to it, and the bridge it opens once it runs.
type Wired = (Ports, Reports, Option<Bridge>);

/// Where a runtime hears of what goes on outside it.
struct Reports {
    /// That a sync is due.
    due: Receiver<()>,
    /// What sign-in came to.
    sign_in: Receiver<Report>,
    /// What came of what agents ask of models and MCP servers.
    outbound: async_runtime::Receiver<OutboundReport>,
}

/// The ports of `desk`'s runtime in `app`.
fn ports(app: &mut App, desk: &Desk) -> Result<Wired, Box<dyn Error>> {
    let pages = manage_pages(app);
    let (reports, sign_in) = sync_channel(Limit::QueueDepth.max());
    let (replies, outbound) = async_runtime::channel(Limit::GatewayStreams.max());
    let tasks = async_runtime::handle().inner().clone();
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
    let mut services: Vec<(_, Arc<dyn StateService>)> = Vec::new();
    for remote in &desk.manifest.state().remote {
        let service = HttpStateService::new(&desk.network, remote.url.clone(), tasks.clone())?;
        services.push((remote.clone(), Arc::new(service)));
    }
    let (due, dues) = sync_channel(1);
    let telemetry = desk.policies.telemetry();
    let spans = telemetry.and_then(|it| audit::spans(&it, &desk.network, &desk.secrets));
    let rules = native_rules(&desk.manifest, &desk.policies);
    let launcher = Launcher::new(random.clone(), rules, desk.manifest.location());
    let launcher = Arc::new(launcher);
    let bridge = Bridge::of(&desk.manifest, &desk.policies, &desk.kept, launcher.clone());
    // A headless desk was checked to have programs and policy that opens its bridge.
    if bridge.is_none() && desk.headless {
        return Err(
            "a headless desk needs its bridge, and the runtime has no folder for it".into(),
        );
    }
    let ports = Ports {
        host: Arc::new(TauriWindowHost::new(app.handle().clone())),
        approver: Some(Arc::new(ApprovalWindows::new(app.handle().clone()))),
        ids: random.clone(),
        events: pages.clone(),
        notifier: notifier(app, desk.headless),
        hotkeys: hotkeys(app.handle()),
        transport: pages,
        bridge: bridge.as_ref().map(Bridge::port),
        processes: Some(launcher),
        outbound: Arc::new(HttpOutbound::new(&desk.network, tasks.clone(), replies)?),
        clock: Arc::new(SystemClock),
        idp: Arc::new(HttpIdp::new(&desk.network, tasks.clone(), reports.clone())?),
        browser: Arc::new(SystemBrowser::new(tasks, reports)),
        secrets: desk.secrets.clone(),
        presence: Arc::new(OsPresence),
        entropy: random,
        state: Arc::new(state),
        sync: (!services.is_empty()).then(|| StateSync { services, due }),
        audit: Arc::clone(&desk.audit),
        telemetry: spans,
        appearance: Arc::new(SystemLookReader),
    };
    let reports = Reports {
        due: dues,
        sign_in,
        outbound,
    };
    Ok((ports, reports, bridge))
}

/// The notifier of `app`, whose toasts show the icon of its windows: the desk's, its theme's or
/// the runtime's. A `headless` desk logs them instead.
fn notifier(app: &App, headless: bool) -> Arc<dyn SystemNotifier> {
    if headless {
        return Arc::new(LoggedNotifier);
    }
    let folder = app.path().app_local_data_dir().ok();
    let notifier = OsNotifier::new(&app.config().identifier);
    Arc::new(notifier.with_logo(app.default_window_icon(), folder))
}

/// Has `runtime` sync each time that is due, and hear the other `reports`, on threads of their own.
fn keep_up(runtime: &Arc<Runtime>, reports: Reports) -> io::Result<()> {
    let Reports {
        due,
        sign_in,
        mut outbound,
    } = reports;
    on_thread(runtime, "qordia-sync", move |runtime| {
        runtime.keep_synced(&due);
    })?;
    on_thread(runtime, "qordia-sign-in", move |runtime| {
        for report in sign_in {
            runtime.on_auth_report(report);
        }
    })?;
    on_thread(runtime, "qordia-gateway", move |runtime| {
        while let Some(report) = outbound.blocking_recv() {
            runtime.on_outbound_report(report);
        }
    })
}

/// Has `runtime` do what `runs` does on a thread of its own, called `name`.
fn on_thread(
    runtime: &Arc<Runtime>,
    name: &str,
    runs: impl FnOnce(&Runtime) + Send + 'static,
) -> io::Result<()> {
    let runtime = Arc::clone(runtime);
    let thread = thread::Builder::new().name(name.to_owned());
    thread.spawn(move || runs(&runtime)).map(drop)
}

/// Points `qordia://` links at this binary, unless a launcher installed on Windows opens them.
/// macOS registers schemes when the app is installed, not at run time.
#[cfg(any(windows, target_os = "linux"))]
fn register_link_scheme(app: &App) {
    use tauri_plugin_deep_link::DeepLinkExt;
    #[cfg(windows)]
    {
        use qordia_adapter_releases::{leave_links_to_launcher, links_open_launcher};
        if let Err(error) = leave_links_to_launcher() {
            tracing::warn!(%error, "cannot leave qordia:// links to the launcher");
        }
        if links_open_launcher() {
            return;
        }
    }
    if let Err(error) = app.deep_link().register_all() {
        tracing::warn!(%error, "cannot register qordia:// links");
    }
}
