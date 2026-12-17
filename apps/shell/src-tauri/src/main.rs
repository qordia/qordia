//! The Qordia runtime. A composition root only: it reads machine policy, finds and loads the
//! desk's manifest and modules as policy allows, builds the adapters, injects them into the
//! runtime, and wires the Tauri plugins, the tray and the windows. It holds no logic.
#![forbid(unsafe_code)]
// Release builds are GUI apps on Windows: no console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// OpenSSL's library names debug files that its build does not keep.
#![cfg_attr(windows, allow(linker_messages))]

mod audit;
mod bridge;
mod crashes;
mod desk;
mod diagnostics;
mod folders;
mod logs;
#[cfg(windows)]
mod watchdog;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

#[cfg(windows)]
use qordia_adapter_audit::run_watcher;
use qordia_adapter_audit::{run_crash_watcher, watch_for_crashes};
use qordia_adapter_http::{FETCH_TIMEOUT, HttpFetch, Network, OFFLINE_TIMEOUT, SystemClock};
use qordia_adapter_keyring::OsKeyring;
use qordia_adapter_policy::{Place, StoredPolicy};
use qordia_adapter_tauri::{
    confirm_link, keep_running_in_tray, plugin, report_failure, serve_bundles, serve_modules,
    serve_theme, watch_pages, with_desk,
};
use qordia_audit::Auditor;
use qordia_auth::desk_of;
use qordia_core::{Clock, Limit, Timestamp};
use qordia_manifest::Manifest;
use qordia_policy::{Policies, PolicyError};
#[cfg(debug_assertions)]
use qordia_policy::{PolicySource, Read};
use qordia_runtime::{
    AUDIT_WAIT, KeptManifests, ManifestSource, ModuleFolders, Oversight, admit_runtime,
    check_headless, check_headless_modules, dev_flag, forget_unpinned, headless_flag, load_bytes,
    load_manifest, load_modules, load_strings, load_team, load_theme, manifest_source,
    other_runtime, read_policy, settle, sign_in_link, theme_app_icon,
};
use qordia_theme::ThemeStack;
use tauri::image::Image;
use tauri::plugin::TauriPlugin;
use url::Url;

use crate::desk::Desk;
use crate::folders::Kept;

fn main() -> ExitCode {
    run_crash_watcher();
    #[cfg(windows)]
    if let Some(watched) = run_watcher(&SystemClock) {
        return exit(watched, false);
    }
    let context = context();
    let kept = Kept::new(&context);
    // The run's log and audit files are named by when it started.
    let started = SystemClock.now();
    logs::start(&kept, started);
    let args: Vec<String> = std::env::args().skip(1).collect();
    let installed = folders::installed_desk(&context);
    if let Some(done) = diagnostics::when_asked(&kept, &args, installed.as_deref()) {
        return done;
    }
    let done = match sign_in_link(&args) {
        Some(link) => hand_over(context, &link),
        None => start(context, kept, started, &args),
    };
    exit(done, headless_flag(&args))
}

/// The exit code for `done`. A failure is told first: to the user, or only on stderr by a
/// `headless` desk, which a script runs.
fn exit(done: Result<(), String>, headless: bool) -> ExitCode {
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            report_failure(&message, headless);
            ExitCode::FAILURE
        }
    }
}

fn start(
    context: tauri::Context<tauri::Wry>,
    kept: Kept,
    started: Timestamp,
    args: &[String],
) -> Result<(), String> {
    // Early, so that a crash from here on leaves a dump.
    let crashes = kept.crashes();
    let _watch = crashes.and_then(|crashes| watch_for_crashes(crashes.folder()));
    let read = read_policy(&stored_policy());
    // Before any flush, as the auditor sends where policy says, over the network policy sets up.
    let network = read.as_ref().map_err(ToString::to_string).and_then(network);
    let secrets = OsKeyring::new().map(Arc::new).map_err(|e| e.to_string());
    let (policies, reach) = (read.as_ref().ok(), network.as_ref().ok());
    let audit = audit::auditor(&kept, started, policies, reach, secrets.as_ref().ok());
    let audit = Arc::new(audit);
    let opened = open(context, args, read, network, kept, secrets, &audit);
    // A desk that runs writes its records as it goes, and the rest as it exits.
    if opened.is_err() {
        audit.flush(AUDIT_WAIT);
    }
    opened
}

/// Opens the desk `args` name, as the machine policy `read` allows, over `network`, with what the
/// runtime `kept` on this computer, and with the keyring `secrets`, with `audit` recording what
/// happens: it runs until the user quits, or hands over to the same desk running already.
fn open(
    context: tauri::Context<tauri::Wry>,
    args: &[String],
    read: Result<Policies, PolicyError>,
    network: Result<Network, String>,
    kept: Kept,
    secrets: Result<Arc<OsKeyring>, String>,
    audit: &Arc<Auditor>,
) -> Result<(), String> {
    let version = context.package_info().version.clone();
    let policies = admit_runtime(read, &version, audit).map_err(|e| e.to_string())?;
    let oversight = Oversight {
        policies: &policies,
        audit,
    };
    let source = find_manifest(args, folders::installed_desk(&context).as_deref())?;
    let (dev, headless) = (dev_flag(args, &policies), headless_flag(args));
    let network = network?;
    let mut fetch = HttpFetch::new(&network, FETCH_TIMEOUT).map_err(|e| e.to_string())?;
    let (manifest, offline) = manifest_of(&source, oversight, &fetch, &kept, &version)?;
    if !may_start(&source, &manifest, &policies, headless)? {
        return Ok(());
    }

    if offline {
        fetch = HttpFetch::new(&network, OFFLINE_TIMEOUT).map_err(|e| e.to_string())?;
    }
    let mut context = for_desk(context, &manifest);
    let own = folders::own_modules(&context);
    let pinned = folders::local_folder(&context, "modules", "no pinned module can run");
    let folders = ModuleFolders {
        own: own.as_deref(),
        pinned: pinned.as_deref(),
        dev,
    };
    let secrets = secrets?;
    // At once, so a slow server holds the desk up for two fetch timeouts at most: the modules'
    // manifests, then their icons. Only a large pinned module, loaded for the first time, takes
    // longer.
    let keyring = secrets.as_ref();
    let (icon, (mut modules, mut left_out), theme, strings, team) =
        tauri::async_runtime::block_on(futures_util::future::join5(
            desk_icon(&manifest, &fetch),
            load_modules(&manifest, &version, &fetch, folders, oversight, keyring),
            load_theme(&manifest, &version, &fetch, folders, oversight, keyring),
            load_strings(&manifest, &version, &fetch, folders, oversight, keyring),
            load_team(&manifest, &fetch, oversight, pinned.as_deref()),
        ));
    for reason in &left_out {
        tracing::warn!(%reason, "a module is left out");
    }
    let (theme, strings, team) = settle(&mut modules, theme, strings, team, &mut left_out);
    if let Some(icon) = windows_icon(icon.as_ref(), theme.as_ref()) {
        context.set_default_window_icon(Some(icon));
    }
    let desk = Desk {
        manifest,
        modules,
        left_out,
        theme,
        team,
        strings,
        icon,
        network,
        secrets,
        dev,
        headless,
        offline,
        policies,
        audit: Arc::clone(audit),
        kept,
    };
    run(context, desk, pinned)
}

/// The manifest `source` names, or the copy `kept` of it while its server does not answer, and
/// whether it is that copy. It warns when the desk is made for a runtime other than `running`.
fn manifest_of(
    source: &ManifestSource,
    oversight: Oversight<'_>,
    fetch: &HttpFetch,
    kept: &Kept,
    running: &semver::Version,
) -> Result<(Manifest, bool), String> {
    let folder = kept.manifests();
    let copies = KeptManifests {
        folder: folder.as_deref(),
        now: SystemClock.now(),
    };
    let loaded = tauri::async_runtime::block_on(load_manifest(source, oversight, fetch, copies));
    let (manifest, kept_at) = loaded.map_err(|e| e.to_string())?;
    if let Some(warning) = other_runtime(&manifest, running) {
        tracing::warn!("{warning}");
    }
    Ok((manifest, kept_at.is_some()))
}

/// The network of the computer, with the CAs and client certificates `policies` set.
fn network(policies: &Policies) -> Result<Network, String> {
    let issuers = policies.client_certificate_issuers();
    Network::new(&policies.custom_cas(), &issuers).map_err(|e| e.to_string())
}

/// Runs `desk` until the user quits, and forgets the modules in `pinned` it no longer pins.
fn run(
    context: tauri::Context<tauri::Wry>,
    desk: Desk,
    pinned: Option<PathBuf>,
) -> Result<(), String> {
    if desk.headless {
        check_headless_modules(&desk.modules).map_err(|e| e.to_string())?;
    }
    let builder = tauri::Builder::default()
        // First, so starting a desk that already runs hands over before the other plugins start.
        .plugin(single_instance())
        .plugin(tauri_plugin_deep_link::init())
        .plugin(plugin(desk.policies.single_sign_on()));
    let builder =
        serve_bundles(watch_pages(builder), desk.manifest.apps()).map_err(|e| e.to_string())?;
    let version = context.package_info().version.to_string();
    let name = &desk.manifest.platform().name;
    let builder = serve_theme(builder, desk.theme.as_ref(), name, &version);
    let (audit, headless) = (Arc::clone(&desk.audit), desk.headless);
    let app = serve_modules(builder, desk.modules.modules())
        .map_err(|e| e.to_string())?
        .setup(move |app| {
            // Here, as only the desk that runs gets this far: a second start hands over first.
            if let Some(pinned) = &pinned {
                tauri::async_runtime::spawn_blocking(forget_unpinned(&desk.manifest, pinned));
            }
            // Tauri panics on a setup error, so failures are reported and end the run here.
            if let Err(error) = desk::setup(app, desk) {
                audit.flush(AUDIT_WAIT);
                report_failure(&error.to_string(), headless);
                app.handle().exit(1);
            }
            Ok(())
        })
        .build(context)
        .map_err(|e| format!("cannot start: {e}"))?;
    app.run(|app, event| {
        #[cfg(windows)]
        watchdog::hear(app, &event);
        bridge::hear(app, &event);
        keep_running_in_tray(app, event);
    });
    Ok(())
}

/// Where this system keeps policy. In a debug build, on a computer with no policy at all,
/// `QORDIA_TEST_POLICY` may name a JSON file to read as the computer's policy instead, for
/// `pnpm test:network`. Where IT sets policy, it is ignored, so that it cannot loosen IT's.
fn stored_policy() -> StoredPolicy {
    let system = StoredPolicy::of_this_system();
    #[cfg(debug_assertions)]
    if let Some(file) = std::env::var_os("QORDIA_TEST_POLICY") {
        if matches!(
            system.read(),
            Ok(Read {
                machine: None,
                user: None
            })
        ) {
            return StoredPolicy::new(Place::Json(PathBuf::from(file)), None);
        }
        tracing::warn!("QORDIA_TEST_POLICY is ignored, as this computer has policy");
    }
    system
}

/// Where the desk's manifest is, from `args`, the current folder, the binary's, and `installed`,
/// the folder of the desk an installer put among the runtime's resources.
fn find_manifest(args: &[String], installed: Option<&Path>) -> Result<ManifestSource, String> {
    let cwd =
        std::env::current_dir().map_err(|e| format!("cannot read the current folder: {e}"))?;
    let exe = std::env::current_exe().ok();
    let exe_dir = exe
        .as_deref()
        .and_then(|exe| exe.parent())
        .map_or_else(|| cwd.clone(), PathBuf::from);
    let beside: Vec<PathBuf> = std::iter::once(exe_dir)
        .chain(installed.map(Path::to_path_buf))
        .collect();
    manifest_source(args, &cwd, &beside).map_err(|e| e.to_string())
}

/// Whether the desk of `manifest` may start: one from a link only once the user confirms it, as
/// nothing but the manifest and its signature is fetched until then. A `headless` desk asks
/// nothing, so it fails if it cannot run under `policies` or would wait for its user.
fn may_start(
    source: &ManifestSource,
    manifest: &Manifest,
    policies: &Policies,
    headless: bool,
) -> Result<bool, String> {
    if headless {
        check_headless(source, manifest, policies).map_err(|e| e.to_string())?;
    }
    if !source.is_from_link() {
        return Ok(true);
    }
    let origin = manifest.location().origin().ascii_serialization();
    Ok(confirm_link(&origin, &manifest.platform().name))
}

/// Hands what the desk is started again with to the desk that runs.
fn single_instance<R: tauri::Runtime>() -> TauriPlugin<R> {
    tauri_plugin_single_instance::init(|app, args, _cwd| {
        with_desk(app, move |desk| desk.on_second_start(&args));
    })
}

/// Hands a sign-in link to the desk it is for, which ends this process.
fn hand_over(context: tauri::Context<tauri::Wry>, link: &Url) -> Result<(), String> {
    let desk = desk_of(link).ok_or("the sign-in link names no desk")?;
    let plugin = tauri_plugin_single_instance::init(|_app, _args, _cwd| {});
    let builder = tauri::Builder::default().plugin(plugin);
    let app = builder.build(identify(context, &desk));
    let app = app.map_err(|error| error.to_string())?;
    // The user may start the desk before they have closed the message.
    tauri_plugin_single_instance::destroy(&app);
    Err("the desk you signed in to is not running: start it, and sign in again".to_owned())
}

/// `context` for the desk of `manifest`: with its identifier, and named after it.
fn for_desk(
    context: tauri::Context<tauri::Wry>,
    manifest: &Manifest,
) -> tauri::Context<tauri::Wry> {
    let mut context = identify(context, manifest.desk_id());
    context.config_mut().product_name = Some(manifest.platform().name.clone());
    context
}

/// `context` with the identifier of the desk `desk_id`, beneath the runtime's own
/// (docs/adr/0002).
fn identify<R: tauri::Runtime>(mut context: tauri::Context<R>, desk_id: &str) -> tauri::Context<R> {
    let identifier = format!("{}.{desk_id}", context.config().identifier);
    context.config_mut().identifier = identifier;
    context
}

/// The runtime's Tauri context, expanded once for the whole binary: on macOS it embeds the
/// Info.plist under a fixed symbol, so a second expansion (as in the tests) would not link.
fn context<R: tauri::Runtime>() -> tauri::Context<R> {
    tauri::generate_context!()
}

/// The icon of the desk's windows: its own, else its theme's app icon, else `None` for the
/// runtime's.
fn windows_icon(
    own: Option<&Image<'static>>,
    theme: Option<&ThemeStack>,
) -> Option<Image<'static>> {
    own.cloned()
        .or_else(|| qordia_adapter_tauri::icon(&theme_app_icon(theme?)?))
}

/// The desk's icon, or `None` to keep the runtime's own when there is none or it is unusable.
async fn desk_icon(manifest: &Manifest, fetch: &HttpFetch) -> Option<Image<'static>> {
    let url = manifest.platform().icon.as_ref()?;
    let loaded = load_bytes(url, Limit::IconBytes.max(), fetch).await;
    let bytes = loaded
        .inspect_err(|error| tracing::warn!(%error, "cannot load the desk icon"))
        .ok()?;
    qordia_adapter_tauri::icon(&bytes.body)
}

#[cfg(test)]
mod acl_tests;
#[cfg(test)]
mod first_party_tests;
