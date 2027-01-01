//! One running desk and its use cases: what pages call, app and module windows, and the
//! desktop agent.

mod agents;
mod answers;
mod bridge;
mod caller;
mod calls;
mod choices;
mod choosing;
mod commanding;
mod controlling;
mod copying;
mod describing;
mod desk_settings;
mod dressing;
mod edges;
mod extensions;
mod fdc3;
mod gauges;
mod grouping;
mod headless;
mod hotkeys;
mod inspecting;
mod intercepting;
mod layouts;
mod leaving;
mod locales;
mod marking;
mod modules;
mod monitors;
mod natives;
mod notifying;
mod opening;
mod ports;
mod protecting;
mod publishing;
mod recovering;
mod refusals;
mod roles;
mod saving;
mod session;
mod settings;
mod slots;
mod splash;
mod state;
mod sync;
mod texts;
mod theming;
mod titling;
mod traces;
mod windows;

use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};

use core::time::Duration;
use qordia_agents::Approving;
use qordia_auth::Broker;
use qordia_core::{AppId, AppKey, InstanceId, Timestamp, lock};
use qordia_fdc3::Agent;
use qordia_manifest::{App, Manifest};
use qordia_modules::{Command, Contributed, Registry};
use qordia_permissions::{Access, Principal};
use qordia_strings::{Locale, Strings};
use qordia_theme::{ThemeStack, default_theme};
use qordia_windows::{DeskText, Kind, WindowError, WindowRegistry};
use qordia_workspace::Documents;
use url::Url;

pub use answers::{Answer, DeskApp, Reply};
pub use bridge::Joining;
pub use caller::Caller;
pub use choosing::Chosen;
pub use ports::Ports;
pub use roles::RoleDefaults;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use roles::with_tokens;
pub use texts::OwnText;
pub use theming::theme_app_icon;

use crate::activity::Activity;
use crate::error::RuntimeError;
use crate::reloading::Reloading;
use choosing::Choosing;
use describing::Waiting;
use edges::Edges;
use intercepting::Intercepting;
use layouts::Layout;
use leaving::Leaving;
use modules::ModuleWindows;
use monitors::Monitors;
use natives::Natives;
use notifying::Notifying;
use opening::{Owned, Start};
use publishing::TeamChange;
use recovering::Recovering;
use roles::{Admitted, Has};
use session::Session;

/// How often the host lets time pass, with [`Runtime::tick`]. A wait times out at most this
/// long after its deadline.
pub const TICK: Duration = Duration::from_millis(500);

/// How long a choice or a notification waits for the page of its module to listen, as the desk
/// starts or someone signs in.
const LISTEN_WAIT: Duration = Duration::from_secs(10);

/// How long a run that ends waits for its audit records to be written and sent.
pub const AUDIT_WAIT: Duration = Duration::from_secs(2);

/// One running desk: its manifest and modules, its windows, its FDC3 desktop agent and the ports
/// it works through.
pub struct Runtime {
    manifest: Manifest,
    /// Every module the desk lists. What its user has of them is in `admitted`.
    all_modules: Registry,
    /// The team's defaults for users with a role.
    team: RoleDefaults,
    /// What the desk has for its user. Held only to read or write it.
    admitted: Mutex<Arc<Admitted>>,
    registry: Mutex<WindowRegistry>,
    /// What the desk knows of the windows that are snapped together. Held across the calls to the host
    /// about them, so it hears of each change in order, and taken before the registry, never after.
    grouping: Mutex<grouping::Grouping>,
    module_windows: Mutex<ModuleWindows>,
    /// The strip each module window keeps while it shows. Held across the calls to the host that
    /// keep or give back a strip (see `runtime/edges.rs`), never across any other port call, and
    /// never taken while `module_windows` is held.
    edges: Mutex<Edges>,
    agent: Mutex<Agent>,
    /// What the desk's agents have in hand. Taken after the agent, and held only to read or write it.
    agents: Mutex<agents::AtWork>,
    /// Those that came for what agents ask outside the desk.
    tokens: agents::Tokens,
    /// When the user approves what agents do.
    approving: Approving,
    marks: Mutex<marking::Marks>,
    /// Held while an app's window is told how to look.
    dressing: Mutex<()>,
    /// Whether app windows may not look as the user has them now.
    redress: AtomicBool,
    /// The intent choices waiting for the user. Held only to read or write them.
    choosing: Mutex<Choosing>,
    /// The notifications waiting for the notification center. Held only to read or write them.
    notifying: Mutex<Notifying>,
    /// The page that handles each module's command. Held only to read or write it.
    handling: Mutex<commanding::Handling>,
    /// The interceptors that listen, and the broadcasts held for them. Taken last.
    intercepting: Mutex<Intercepting>,
    waiting: Mutex<Vec<Waiting>>,
    /// Drives the user's session, if the manifest has `auth`.
    broker: Option<Mutex<Broker<Reply>>>,
    /// Held only to read or write it.
    session: Mutex<Session>,
    /// What belongs to each window of an app or a module. Held only to read or write it.
    owned: Mutex<BTreeMap<InstanceId, Owned>>,
    /// The programs on the desk's local bridge.
    clients: Mutex<bridge::Clients>,
    extensions: Mutex<extensions::Extensions>,
    natives: Mutex<Natives>,
    /// The desk's layout. The registry may be taken while it is held, but no port is called.
    layout: Mutex<Layout>,
    leaving: Mutex<Leaving>,
    /// Tells that the last sync was asked for, or that a service has done it.
    last_sync: Condvar,
    /// The changes to the team's workspaces that wait for the next sync, and who hears of each.
    team_changes: Mutex<Vec<(TeamChange, Reply)>>,
    /// The pages that failed. Held only to read or write it.
    recovering: Mutex<Recovering>,
    /// Held only to read or write it.
    monitors: Mutex<Monitors>,
    /// Held while apps hear what a state key or the desk's look has become.
    telling: Mutex<()>,
    /// The desk's theme: Qordia's default unless the desk names another.
    theme: Option<ThemeStack>,
    /// Whether the desk's own icon loaded, which wins over the theme's in the tray.
    own_icon: bool,
    /// The icons of the desk's categories, as `data:` URLs by category key.
    category_icons: BTreeMap<String, Url>,
    /// The strings of the desk's theme and string packages.
    strings: Strings,
    /// The system's locale, if known.
    system_locale: Option<Locale>,
    /// The locales of the strings module pages were given, once one asked for its strings. Held
    /// only to read or write it.
    given_locales: Mutex<Option<Vec<Locale>>>,
    /// Whether machine policy leaves the computer unmanaged, which the tray says.
    unmanaged: bool,
    /// Whether the desk runs headless, without windows.
    headless: bool,
    /// What the desk's own text in its tray, About page and module windows' titles was for, once
    /// shown: the locales, and the roles of the user, who has only some commands. Held only to
    /// read or write it.
    texted: Mutex<Option<(Vec<Locale>, DeskText)>>,
    /// What the system last asked for, and the look pages last heard of. Held only to read or
    /// write it.
    appearance: Mutex<theming::Appearance>,
    /// When the splash began to show, while it shows. Held only to read or write it.
    splash: Mutex<Option<Timestamp>>,
    /// Which desk window has the keyboard. Held while the hotkeys port is told, so the system
    /// hears of each change in order; taken before the session and the window registries, never
    /// after.
    keyboard: Mutex<Option<InstanceId>>,
    /// What the user copied last, if it stays in the desk. Held only to read or write it.
    copied: Mutex<Option<copying::Copied>>,
    /// What the system's clipboard holds in its place: the same for every window the desk opens, as
    /// pages look for it, whatever the user's locale becomes.
    copy_notice: OnceLock<String>,
    /// Every command with the key that runs it for the signed-in user, in the desk's order. Held
    /// only to read or write it, and taken after the keyboard, never before.
    keys: Mutex<Vec<Contributed<Command>>>,
    /// Whether the secret store still has a session that is over. Changes with the broker held.
    uncleared: AtomicBool,
    /// What happened lately, on a desk started with `--dev` only.
    activity: Option<Activity>,
    /// The modules on this computer, whose windows load them again when they change, on a desk
    /// started with `--dev` only.
    reloading: Option<Reloading>,
    /// Why each module the desk lists but did not load was left out.
    left_out: Mutex<Vec<String>>,
    /// Layouts and state.
    documents: Documents,
    ports: Ports,
}

impl Runtime {
    /// A runtime for `manifest` and its `modules`, with no windows open. Only the desk that runs
    /// makes one, so its run of audit records begins.
    #[must_use]
    pub fn new(manifest: Manifest, modules: Registry, ports: Ports) -> Self {
        ports.audit.begin();
        let approving = Approving::by(ports.approver.is_some());
        let admitted = Admitted::new(&manifest, &modules, Has::default(), false, approving);
        let broker = manifest.auth().map(|a| Broker::new(manifest.desk_id(), a));
        Self {
            manifest,
            all_modules: modules,
            team: RoleDefaults::new(),
            agent: Mutex::new(Agent::new(Arc::clone(&admitted.directory))),
            keys: Mutex::new(admitted.modules.commands().to_vec()),
            admitted: Mutex::new(Arc::new(admitted)),
            registry: Mutex::new(WindowRegistry::new()),
            grouping: Mutex::default(),
            module_windows: Mutex::default(),
            edges: Mutex::default(),
            agents: Mutex::default(),
            tokens: agents::Tokens::default(),
            approving,
            marks: Mutex::default(),
            dressing: Mutex::default(),
            redress: AtomicBool::default(),
            choosing: Mutex::default(),
            notifying: Mutex::default(),
            handling: Mutex::default(),
            intercepting: Mutex::default(),
            waiting: Mutex::new(Vec::new()),
            session: Mutex::new(Session::new(broker.as_ref())),
            broker: broker.map(Mutex::new),
            owned: Mutex::new(BTreeMap::new()),
            clients: Mutex::default(),
            extensions: Mutex::default(),
            natives: Mutex::default(),
            layout: Mutex::new(Layout::default()),
            leaving: Mutex::default(),
            last_sync: Condvar::new(),
            team_changes: Mutex::default(),
            recovering: Mutex::default(),
            monitors: Mutex::new(Monitors::default()),
            telling: Mutex::new(()),
            theme: default_theme().ok().map(ThemeStack::plain),
            own_icon: false,
            category_icons: BTreeMap::new(),
            strings: Strings::default(),
            system_locale: None,
            given_locales: Mutex::default(),
            unmanaged: false,
            headless: false,
            texted: Mutex::default(),
            appearance: Mutex::default(),
            splash: Mutex::default(),
            keyboard: Mutex::default(),
            copied: Mutex::default(),
            copy_notice: OnceLock::new(),
            uncleared: AtomicBool::new(false),
            activity: None,
            reloading: None,
            left_out: Mutex::default(),
            documents: ports.documents(),
            ports,
        }
    }

    /// The desk's manifest.
    #[must_use]
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// What each app may do over IPC, for the host to enforce before any window opens.
    #[must_use]
    pub fn access(&self) -> Vec<Access> {
        let apps = self.manifest.apps().iter();
        apps.filter_map(|app| qordia_permissions::decide(app.into()))
            .collect()
    }

    /// What each module may do over IPC, likewise.
    #[must_use]
    pub fn module_access(&self) -> Vec<Access> {
        let modules = self.all_modules.modules().iter();
        let modules = modules.filter_map(|l| qordia_permissions::decide(Principal::Module(l)));
        modules.collect()
    }

    /// Opens a window of `app`. The window counts as launched once the host reports it opened.
    ///
    /// # Errors
    ///
    /// [`RuntimeError::UnknownApp`] for an app the desk does not have for its user,
    /// [`RuntimeError::Auth`] when nobody is signed in, [`RuntimeError::Window`] at a window cap,
    /// and [`RuntimeError::Host`] when the host refuses the request.
    pub fn launch_app(&self, app: &AppId) -> Result<InstanceId, RuntimeError> {
        self.launch(app, Start::default())
    }

    /// Lets time pass, which fails what has waited too long. The host calls it every [`TICK`].
    pub fn tick(&self) {
        self.layout_tick();
        self.splash_tick();
        // Only windows hear of screens and the system's look.
        if !self.headless {
            self.check_monitors();
            self.groups_tick();
            self.check_appearance();
        }
        self.session_tick();
        self.interceptors_tick();
        self.fdc3_tick();
        self.choices_tick();
        self.notifications_tick();
        self.expire_waiting();
        self.recover_tick();
        self.processes_tick();
        self.reload_modules();
        self.agents_tick();
        self.titles_tick();
        self.dress_tick();
        self.ports.audit.tick();
    }

    /// The manifest's app `id`, for the user or not.
    fn any_app(&self, id: &AppId) -> Result<&App, RuntimeError> {
        let app = self.manifest.app(id);
        app.ok_or_else(|| RuntimeError::UnknownApp(id.clone()))
    }

    /// The app `id`. One that is not for the user's roles is as unknown as one that is not in the
    /// manifest.
    fn app(&self, id: &AppId) -> Result<&App, RuntimeError> {
        let app = self.any_app(id).ok().filter(|app| self.admitted().has(app));
        app.ok_or_else(|| RuntimeError::UnknownApp(id.clone()))
    }

    /// The app or module `id`, if the desk has it for its user.
    fn member(&self, id: &AppId) -> Option<Principal<'_>> {
        if let Some(loaded) = self.module_by(id) {
            let theirs = self.admitted().has_module(loaded);
            return theirs.then_some(Principal::Module(loaded));
        }
        self.app(id).ok().map(Principal::App)
    }

    /// The app of `instance`, whose window is opening or open.
    fn app_of(&self, instance: &InstanceId) -> Result<&App, RuntimeError> {
        let app = self.registry().app_of(instance).cloned();
        self.any_app(&app.ok_or_else(|| WindowError::UnknownInstance(instance.clone()))?)
    }

    /// The kind and key of the window of `instance`, an app's or a module's, opening or open:
    /// what the host names it by.
    ///
    /// # Errors
    ///
    /// [`RuntimeError::Window`] for an instance with no window.
    pub fn window_key(&self, instance: &InstanceId) -> Result<(Kind, &AppKey), RuntimeError> {
        Ok(match self.owner_of(instance)? {
            Principal::App(app) => (Kind::App, &app.key),
            Principal::Module(loaded) => (Kind::Module, loaded.module.id.key()),
        })
    }

    /// The registry, held only for one statement at a time and never across a call to a port.
    fn registry(&self) -> MutexGuard<'_, WindowRegistry> {
        lock(&self.registry)
    }
}
