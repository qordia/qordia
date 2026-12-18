//! The Qordia launcher (ADR 0021): where it is installed it owns `qordia://` links, picks the
//! runtime each desk opens on, fetching and checking it first if need be, and starts it. It is a
//! composition root, as the shell is: `qordia-runtime::releases` decides. A Tauri app with no
//! window, as macOS sends links only to an app.
#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::Path;
use std::process::ExitCode;

use qordia_adapter_audit::{LocalFolder, start_logging};
use qordia_adapter_http::{FETCH_TIMEOUT, HttpFetch, Network, SystemClock};
use qordia_adapter_policy::StoredPolicy;
use qordia_adapter_releases::{
    FolderStore, Published, installed_for, installer_folder, user_folder,
};
use qordia_adapter_tauri::{report_failure, tell};
use qordia_audit::Exit;
use qordia_core::Clock;
use qordia_policy::{Policies, RUNTIME_PLATFORM};
use qordia_releases::Rules;
use qordia_runtime::{
    Installed, KeptManifests, Outcome, Releases, Runtimes, desk_pin, manifest_source, read_policy,
    release_rules, rollback_flag,
};
use semver::Version;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let runtime = LocalFolder::new(env!("CARGO_PKG_VERSION").to_owned());
    start_logging(runtime.logs(), SystemClock.now(), "launcher");
    if rollback_flag(&args) {
        let rolled = roll_back();
        tell(&rolled);
        return if rolled.is_ok() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }
    let code = reported(run(&args, runtime.manifests().as_deref()));
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}

/// The exit code of what `went`, once a failure is reported.
fn reported(went: Result<i32, String>) -> i32 {
    went.unwrap_or_else(|why| {
        report_failure(&why, false);
        1
    })
}

/// The app, which owns `qordia://` links.
fn app() -> Result<tauri::App, String> {
    tauri::Builder::default()
        .plugin(tauri_plugin_deep_link::init())
        .build(tauri::generate_context!())
        .map_err(|error| format!("the launcher cannot start: {error}"))
}

/// Opens the desk `args` name, with the copies of manifests the runtime keeps in `manifests`,
/// once `qordia://` links come to the launcher, and gives the exit code to end with.
#[cfg(not(target_os = "macos"))]
fn run(args: &[String], manifests: Option<&Path>) -> Result<i32, String> {
    use tauri_plugin_deep_link::DeepLinkExt;
    let app = app()?;
    if let Err(error) = app.deep_link().register_all() {
        tracing::warn!(%error, "cannot register qordia:// links");
    }
    launch(args, manifests)
}

/// Opens the desk `args` name, or each that a link the system opens the launcher with names, with
/// the copies of manifests the runtime keeps in `manifests`, until the last has started, and gives
/// the last one's exit code. A link comes as an event, and the launcher starts with no arguments
/// for it.
#[cfg(target_os = "macos")]
fn run(args: &[String], manifests: Option<&Path>) -> Result<i32, String> {
    let mut app = app()?;
    app.set_activation_policy(tauri::ActivationPolicy::Accessory);
    let opening = mac::Opening::new(app.handle().clone(), manifests.map(Path::to_path_buf));
    if !args.is_empty() {
        opening.open(args.to_vec());
    }
    opening.ends_if_idle();
    Ok(app.run_return(move |_, event| opening.opened(event)))
}

/// What the launcher works with: who it was installed for, the runtimes kept, machine policy, and
/// where releases are published.
struct Launcher {
    installed: Installed,
    store: FolderStore,
    policies: Policies,
    published: Published,
}

impl Launcher {
    fn new() -> Result<Self, String> {
        let launcher = std::env::current_exe()
            .map_err(|error| format!("the launcher cannot find itself: {error}"))?;
        let user = user_folder().ok_or("the folder for this user's local data cannot be found")?;
        let read = read_policy(&StoredPolicy::for_this_computer());
        let policies = read.map_err(|error| format!("machine policy cannot be read: {error}"))?;
        let installer = installer_folder(&launcher, &user);
        Ok(Self {
            installed: installed_for(&launcher),
            store: FolderStore::new(user, installer),
            policies,
            published: Published::qordia()?,
        })
    }

    fn runtimes(&self) -> Runtimes<'_, FolderStore> {
        Runtimes {
            store: &self.store,
            clock: &SystemClock,
            keys: &self.published.keys,
            platform: RUNTIME_PLATFORM,
        }
    }

    fn rules(&self) -> Rules<impl Fn(&Version) -> Result<(), String> + '_> {
        release_rules(&self.policies, self.installed.unset_update_mode())
    }
}

/// Opens the desk `args` name on the runtime chosen for it, with the copies of manifests in
/// `manifests`, and gives the exit code to end with.
fn launch(args: &[String], manifests: Option<&Path>) -> Result<i32, String> {
    let launcher = Launcher::new()?;
    let network = Network::with_policies(&launcher.policies).map_err(|e| e.to_string())?;
    let fetch = HttpFetch::new(&network, FETCH_TIMEOUT).map_err(|e| e.to_string())?;
    let pin = tauri::async_runtime::block_on(pin_of(args, &launcher.policies, &fetch, manifests));
    let releases = Releases {
        runtimes: launcher.runtimes(),
        fetch: &fetch,
        releases: &launcher.published.releases,
        channels: &launcher.published.channels,
    };
    let (desk, rules) = ((pin.as_ref(), args, launcher.installed), launcher.rules());
    let launching = releases.launch(desk, &rules, &launcher.store);
    let went = tauri::async_runtime::block_on(launching).map_err(|e| e.to_string())?;
    for warning in &went.warnings {
        tracing::warn!("{warning}");
    }
    match went.outcome {
        Outcome::Runs(version) => {
            tracing::info!(%version, "a desk opens");
            Ok(0)
        }
        Outcome::Ended(_, Exit::Code(code)) => Ok(i32::try_from(code).unwrap_or(1)),
        Outcome::Ended(_, Exit::Signal(_)) => Ok(1),
        Outcome::Nothing(why) => Err(why),
    }
}

/// The runtime's version the desk `args` name pins, as far as is known before its user confirms
/// it, with the copies of manifests in `manifests`. None for a sign-in's link, which names no desk.
async fn pin_of(
    args: &[String],
    policies: &Policies,
    fetch: &HttpFetch,
    manifests: Option<&Path>,
) -> Option<Version> {
    let cwd = std::env::current_dir().ok()?;
    let source = manifest_source(args, &cwd, &[]).ok()?;
    let copies = KeptManifests {
        folder: manifests,
        now: SystemClock.now(),
    };
    desk_pin(&source, policies, fetch, copies).await
}

/// Marks the newest version bad, and says which, or why none.
fn roll_back() -> Result<String, String> {
    let launcher = Launcher::new()?;
    let rolled = launcher.runtimes().roll_back(&launcher.rules());
    match rolled.map_err(|error| error.to_string())? {
        Some(version) => Ok(format!(
            "Qordia {version} is rolled back: desks that do not pin a version open on the one \
             before it"
        )),
        None => Err("no version can be rolled back, as no other installed may run".to_owned()),
    }
}

/// Links on macOS, which come to the running launcher as events.
#[cfg(target_os = "macos")]
mod mac {
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use tauri::{AppHandle, RunEvent};

    /// How long the launcher waits for a link when it starts with no arguments, as when someone
    /// starts it from the Finder.
    const IDLE: core::time::Duration = core::time::Duration::from_secs(30);

    /// The desks being opened, each away from the thread that runs `app`, which ends once none is.
    pub(super) struct Opening {
        app: AppHandle,
        pending: Arc<AtomicUsize>,
        manifests: Option<PathBuf>,
    }

    impl Opening {
        pub(super) fn new(app: AppHandle, manifests: Option<PathBuf>) -> Self {
            let pending = Arc::new(AtomicUsize::new(0));
            Self {
                app,
                pending,
                manifests,
            }
        }

        /// Opens the desk `args` name.
        pub(super) fn open(&self, args: Vec<String>) {
            self.pending.fetch_add(1, Ordering::SeqCst);
            let (app, pending) = (self.app.clone(), Arc::clone(&self.pending));
            let manifests = self.manifests.clone();
            std::thread::spawn(move || {
                let code = super::reported(super::launch(&args, manifests.as_deref()));
                started(&app, &pending, code);
            });
        }

        /// Opens each desk a link in `event` names.
        pub(super) fn opened(&self, event: RunEvent) {
            let RunEvent::Opened { urls } = event else {
                return;
            };
            for url in urls {
                self.open(vec![url.to_string()]);
            }
        }

        /// Ends the app if, a while after it starts, it opens no desk.
        pub(super) fn ends_if_idle(&self) {
            let (app, pending) = (self.app.clone(), Arc::clone(&self.pending));
            std::thread::spawn(move || {
                std::thread::sleep(IDLE);
                idle(&app, &pending);
            });
        }
    }

    /// Ends `app` with `code`, that of a desk that started, if no other is `pending`.
    fn started(app: &AppHandle, pending: &AtomicUsize, code: i32) {
        if pending.fetch_sub(1, Ordering::SeqCst) == 1 {
            app.exit(code);
        }
    }

    /// Ends `app` if no desk is `pending`.
    fn idle(app: &AppHandle, pending: &AtomicUsize) {
        if pending.load(Ordering::SeqCst) == 0 {
            app.exit(0);
        }
    }
}
