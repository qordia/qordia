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
mod launcher;
#[cfg(windows)]
mod watchdog;

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

#[cfg(windows)]
use qordia_adapter_audit::run_watcher;
use qordia_adapter_audit::{LocalFolder, run_crash_watcher, start_logging, watch_for_crashes};
use qordia_adapter_http::{FETCH_TIMEOUT, HttpFetch, Network, OFFLINE_TIMEOUT, SystemClock};
use qordia_adapter_keyring::OsKeyring;
use qordia_adapter_policy::StoredPolicy;
use qordia_adapter_tauri::{
    check_webview2_here, confirm_link, keep_running_in_tray, plugin, report_failure, serve_bundles,
    serve_modules, serve_theme, watch_pages, with_desk,
};
use qordia_audit::Auditor;
use qordia_auth::{SecretString, desk_of};
use qordia_core::{Clock, Limit, Timestamp};
use qordia_manifest::Manifest;
use qordia_policy::{Policies, PolicyError};
use qordia_runtime::{
    AUDIT_WAIT, KeptManifests, KeyChange, ManifestSource, ModuleFolders, Oversight, admit_runtime,
    check_headless, check_headless_modules, dev_flag, forget_key, forget_unpinned, from_launcher,
    headless_flag, keep_key, key_change, load_bytes, load_manifest, load_modules, load_strings,
    load_team, load_theme, manifest_source, other_runtime, read_policy, settle, sign_in_link,
    theme_app_icon,
};
use qordia_theme::ThemeStack;
use tauri::image::Image;
use tauri::plugin::TauriPlugin;
use url::Url;

use crate::desk::Desk;

fn main() -> ExitCode {
    run_crash_watcher();
    #[cfg(windows)]
    if let Some(watched) = run_watcher(&SystemClock) {
        return exit(watched, false);
    }
    let context = context();
    let kept = folders::kept(&context);
    // The run's log and audit files are named by when it started.
    let started = SystemClock.now();
    start_logging(kept.logs(), started, "runtime");
    let args: Vec<String> = std::env::args().skip(1).collect();
    let installed = folders::installed_desk(&context);
    if let Some(done) = diagnostics::when_asked(&kept, &args, installed.as_deref()) {
        return done;
    }
    let done = match sign_in_link(&args) {
        Some(link) => hand_over(context, &link),
        None => start(context, kept, started, &args),
    };
    exit(done, shows_nothing(&args))
}

/// Whether `args` ask for no window: for a headless desk, or only for a change to a key.
fn shows_nothing(args: &[String]) -> bool {
    headless_flag(args) || !matches!(key_change(args), Ok(None))
}

/// The exit code for `done`. A failure is told first: to the user, or only on stderr by a run that
/// `shows_nothing`, as a script may have started it.
fn exit(done: Result<(), String>, shows_nothing: bool) -> ExitCode {
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            report_failure(&message, shows_nothing);
            ExitCode::FAILURE
        }
    }
}

fn start(
    context: tauri::Context<tauri::Wry>,
    kept: LocalFolder,
    started: Timestamp,
    args: &[String],
) -> Result<(), String> {
    // Early, so that a crash from here on leaves a dump.
    let crashes = kept.crashes();
    let _watch = crashes.and_then(|crashes| watch_for_crashes(crashes.folder()));
    let read = read_policy(&StoredPolicy::for_this_computer());
    // Before any flush, as the auditor sends where policy says, over the network policy sets up.
    let network = read
        .as_ref()
        .map_err(ToString::to_string)
        .and_then(|policies| Network::with_policies(policies).map_err(|error| error.to_string()));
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
    kept: LocalFolder,
    secrets: Result<Arc<OsKeyring>, String>,
    audit: &Arc<Auditor>,
) -> Result<(), String> {
    let version = context.package_info().version.clone();
    let policies = admit_runtime(read, &version, audit).map_err(|e| e.to_string())?;
    check_webview2_here(shows_nothing(args)).map_err(|refusal| refusal.to_string())?;
    let oversight = Oversight {
        policies: &policies,
        audit,
    };
    let source = find_manifest(args, folders::installed_desk(&context).as_deref())?;
    let (dev, headless) = (dev_flag(args, &policies), headless_flag(args));
    let network = network?;
    let mut fetch = HttpFetch::new(&network, FETCH_TIMEOUT).map_err(|e| e.to_string())?;
    let (manifest, offline) = manifest_of(&source, oversight, &fetch, &kept, &version)?;
    let secrets = secrets?;
    if keeps_key(args, &manifest, &secrets)? || !may_start(&source, &manifest, &policies, headless)?
    {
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
        from_launcher: from_launcher(args),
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
    kept: &LocalFolder,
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

/// Whether `args` ask only for a change to a key of the desk of `manifest`, which it then makes in
/// `secrets`, with the key that stdin gives, and says on stderr what came of it.
fn keeps_key(args: &[String], manifest: &Manifest, secrets: &OsKeyring) -> Result<bool, String> {
    let Some(change) = key_change(args).map_err(|e| e.to_string())? else {
        return Ok(false);
    };
    let told = match change {
        KeyChange::Set(id) => keep_key(manifest, &id, &given_key()?, secrets),
        KeyChange::Remove(id) => forget_key(manifest, &id, secrets),
    };
    eprintln!("{}", told.map_err(|e| e.to_string())?);
    Ok(true)
}

/// The key that stdin gives.
fn given_key() -> Result<SecretString, String> {
    let mut given = String::new();
    // Enough to tell that a longer one is.
    let most = 2 * Limit::EndpointKeyLength.max() as u64;
    let read = std::io::stdin().take(most).read_to_string(&mut given);
    read.map_err(|error| format!("cannot read the key: {error}"))?;
    Ok(given.into())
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
    let notices = folders::notices(&context);
    let builder = serve_theme(builder, desk.theme.as_ref(), name, &version, notices);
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
    let endpoints = manifest.endpoints().iter();
    let hosts = endpoints.filter_map(|it| it.url.host_str()).collect();
    Ok(confirm_link(&origin, &manifest.platform().name, &hosts))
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
