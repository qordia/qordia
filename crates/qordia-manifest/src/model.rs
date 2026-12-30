//! The checked manifest: typed ids, resolved locations and validated sizes. Every value
//! here passed the checks in `check`, so consumers need not check again.

use core::fmt;
use core::time::Duration;
use std::collections::{BTreeMap, BTreeSet};

use qordia_core::{AppId, AppKey, Id, IdKind, Scope};
use qordia_types::manifest_v1::{
    self, DeskWindows, Icon, IntentHandler, LocalMode, Permission, Screenshot, WindowTitle,
};
use qordia_windows::{Protection, Size};
use qordia_workspace::{Key, PlatformId, SyncedKind};
use url::Url;

use crate::categories::Category;
use crate::endpoints::Endpoint;
use crate::entry::{ModuleEntry, ModuleSource};
use crate::team::DeskTeam;
use crate::theme::DeskTheme;

/// Marker for [`WorkspaceId`].
pub enum WorkspaceKind {}
impl IdKind for WorkspaceKind {
    const NAME: &'static str = "workspace";
}
/// The `id` of a workspace in the manifest.
pub type WorkspaceId = Id<WorkspaceKind>;

/// A checked platform manifest. App ids, app keys and workspace ids are unique, and every
/// workspace names only apps in the manifest.
#[derive(Debug)]
pub struct Manifest {
    pub(crate) location: Url,
    pub(crate) source: Source,
    pub(crate) desk_id: String,
    pub(crate) platform: Platform,
    pub(crate) apps: Vec<App>,
    pub(crate) categories: Vec<Category>,
    pub(crate) endpoints: Vec<Endpoint>,
    pub(crate) workspaces: Vec<Workspace>,
    pub(crate) start_workspace: Option<WorkspaceId>,
    pub(crate) auth: Option<Auth>,
    pub(crate) state: State,
    pub(crate) modules: Vec<ModuleEntry>,
    pub(crate) extensions: Vec<ModuleEntry>,
    pub(crate) theme: DeskTheme,
    pub(crate) windows: DeskWindows,
    pub(crate) team: Option<DeskTeam>,
    pub(crate) strings: Vec<ModuleSource>,
    /// The most that users may take out of any window.
    pub(crate) protection: Protection,
    pub(crate) runtime_version: Option<semver::Version>,
}

/// The bytes a manifest was parsed from, of which `Debug` shows only how many there are, as
/// they may hold what the desk keeps secret.
pub(crate) struct Source(pub(crate) Vec<u8>);

impl fmt::Debug for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} bytes", self.0.len())
    }
}

impl Manifest {
    /// Where the manifest was loaded from, after any redirects.
    #[must_use]
    pub fn location(&self) -> &Url {
        &self.location
    }

    /// The bytes it was parsed from, as they were loaded.
    #[must_use]
    pub fn source(&self) -> &[u8] {
        &self.source.0
    }

    /// A stable name for this desk: `platform.id`, plus the host when the manifest came from
    /// the network. The runtime keys each desk's data and single-instance lock on it.
    #[must_use]
    pub fn desk_id(&self) -> &str {
        &self.desk_id
    }

    /// The desk's identity and branding.
    #[must_use]
    pub fn platform(&self) -> &Platform {
        &self.platform
    }

    /// The apps, in manifest order.
    #[must_use]
    pub fn apps(&self) -> &[App] {
        &self.apps
    }

    /// The app with this id.
    #[must_use]
    pub fn app(&self, id: &AppId) -> Option<&App> {
        self.apps.iter().find(|app| app.id == *id)
    }

    /// The workspaces, in manifest order.
    #[must_use]
    pub fn workspaces(&self) -> &[Workspace] {
        &self.workspaces
    }

    /// The workspace to open at start-up, if `platform.startWorkspace` names one.
    #[must_use]
    pub fn start_workspace(&self) -> Option<&Workspace> {
        let id = self.start_workspace.as_ref()?;
        self.workspaces.iter().find(|w| w.id == *id)
    }

    /// Leaves the apps `refused` names off the desk and out of its workspaces, as machine policy may
    /// require.
    pub fn leave_out(&mut self, refused: impl Fn(&AppId) -> bool) {
        self.apps.retain(|app| !refused(&app.id));
        for workspace in &mut self.workspaces {
            workspace.apps.retain(|app| !refused(app));
        }
    }

    /// How the desk's user signs in, if they do.
    #[must_use]
    pub const fn auth(&self) -> Option<&Auth> {
        self.auth.as_ref()
    }

    /// How layouts and app state are kept.
    #[must_use]
    pub const fn state(&self) -> &State {
        &self.state
    }

    /// Keeps layouts and app state in memory only, whatever the manifest asks for, as machine
    /// policy may require.
    pub const fn keep_in_memory(&mut self) {
        self.state.local = LocalMode::Memory;
    }

    /// Lets the desk work for at most `grace` when it cannot reach its sign-in provider, as machine
    /// policy may require.
    pub fn limit_offline(&mut self, grace: Duration) {
        if let Some(auth) = &mut self.auth {
            auth.offline = Some(grace);
        }
    }

    /// The most that users may take out of the windows of any app or module: everything, unless
    /// [`Self::protect`] narrows it. An app's own [`App::protection`] may be stricter.
    #[must_use]
    pub const fn protection(&self) -> Protection {
        self.protection
    }

    /// Lets users take no more than `protection` out of any window, as machine policy may require.
    pub const fn protect(&mut self, protection: Protection) {
        self.protection = protection;
    }

    /// The modules the desk lists, in order, or Qordia's own ([`FIRST_PARTY`]) when it has no
    /// `modules` list. No two have the same source.
    ///
    /// [`FIRST_PARTY`]: crate::FIRST_PARTY
    #[must_use]
    pub fn modules(&self) -> &[ModuleEntry] {
        &self.modules
    }

    /// The extensions the desk lists, in order: modules whose program the runtime starts, each
    /// from a package or folder on this computer. No two, nor any extension and module, have the
    /// same source.
    #[must_use]
    pub fn extensions(&self) -> &[ModuleEntry] {
        &self.extensions
    }

    /// Whether programs join the desk over its local bridge: it has an app of `type` `other`, which
    /// opens in no window, or an extension.
    #[must_use]
    pub fn has_programs(&self) -> bool {
        let apps = self.apps.iter();
        !self.extensions.is_empty() || apps.into_iter().any(|app| !app.source.has_windows())
    }

    /// The desk's theme.
    #[must_use]
    pub const fn theme(&self) -> &DeskTheme {
        &self.theme
    }

    /// How windows behave, less what is left to the defaults.
    #[must_use]
    pub const fn windows(&self) -> &DeskWindows {
        &self.windows
    }

    /// Where the team's defaults are, if the desk has any.
    #[must_use]
    pub const fn team(&self) -> Option<&DeskTeam> {
        self.team.as_ref()
    }

    /// The runtime's version the desk is made for, if it names one.
    #[must_use]
    pub const fn runtime_version(&self) -> Option<&semver::Version> {
        self.runtime_version.as_ref()
    }

    /// Where each of its string packages comes from, in its order.
    #[must_use]
    pub fn strings(&self) -> &[ModuleSource] {
        &self.strings
    }
}

/// How the desk's user signs in, through an OIDC provider.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Auth {
    /// The provider's issuer URL, as its own documents spell it.
    pub issuer: String,
    /// The desk's public client id there.
    pub client_id: String,
    /// The scopes apps may have tokens for, `openid` among them.
    pub scopes: BTreeSet<Scope>,
    /// Where the provider sends the browser back to: http on a loopback host, or
    /// `qordia://auth`.
    pub redirect: Url,
    /// How long the user may be idle before the desk locks.
    pub idle: Option<Duration>,
    /// How long after sign-in the desk locks.
    pub longest: Option<Duration>,
    /// How long the desk works when it cannot reach the provider, counted from when the provider
    /// last confirmed the session. Machine policy sets it, not the manifest.
    pub offline: Option<Duration>,
    /// The roles the desk grants its user, if any.
    pub roles: Option<Roles>,
}

/// The roles a desk grants its user, from a claim of the provider's ID token.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Roles {
    /// The claim, as the provider names it, such as `groups`.
    pub claim: String,
    /// Each role, by name, and the values of the claim that grant it.
    pub grants: BTreeMap<String, BTreeSet<String>>,
    /// Those whose users are admins: they publish the team's layouts, and see what the desk's
    /// installations run.
    pub admins: BTreeSet<String>,
}

impl Roles {
    /// Whether a user with the roles `granted` is an admin.
    #[must_use]
    pub fn has_admin(&self, granted: &BTreeSet<String>) -> bool {
        !self.admins.is_disjoint(granted)
    }
}

/// How layouts and app state are kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    /// How often the open windows are saved for the next start.
    pub autosave: Duration,
    /// Where the desk keeps its own copy of them.
    pub local: LocalMode,
    /// The services that keep them too, if any: each kind of document is one's.
    pub remote: Vec<RemoteState>,
    /// The team's saved workspace that users start with.
    pub workspace: Option<Key>,
}

/// A state service.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteState {
    /// The kinds of document it keeps, at least one.
    pub kinds: BTreeSet<SyncedKind>,
    /// Its URL: https, or http on a loopback host.
    pub url: Url,
    /// The scopes of an access token for it, which no app may have.
    pub scopes: BTreeSet<Scope>,
    /// Whether to listen for changes.
    pub live: bool,
}

/// The desk's identity and branding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Platform {
    /// `platform.id`: lowercase letters, digits and hyphens.
    pub id: PlatformId,
    /// Display name.
    pub name: String,
    /// Tray and window icon: a `file:` URL in the manifest's folder, or a network URL.
    pub icon: Option<Url>,
}

/// One app the desk can launch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    /// `appId`.
    pub id: AppId,
    /// The id's key, unique in this manifest.
    pub key: AppKey,
    /// Display title.
    pub title: String,
    /// Where the app loads from.
    pub source: AppSource,
    /// Initial window size.
    pub size: Size,
    /// Whether the user can resize its windows.
    pub resizable: bool,
    /// Whether its windows show the user channel they are on.
    pub shows_channel: bool,
    /// Whose title its windows have.
    pub window_title: WindowTitle,
    /// The session whose cookies and storage it shares with the other apps that name it, or
    /// `None` to keep its own.
    pub session: Option<String>,
    /// What the user may take out of its windows, as far as the manifest goes.
    pub protection: Protection,
    /// The roles whose users have it, all of them the desk's, or none for everyone.
    pub roles: BTreeSet<String>,
    /// The platform features it may use. Nothing else is granted.
    pub permissions: BTreeSet<Permission>,
    /// The scopes it may have access tokens for, all of them the desk's.
    pub scopes: BTreeSet<Scope>,
    /// How it describes itself to other FDC3 apps.
    pub listing: Listing,
    /// The intents it handles (`interop.intents.listensFor`), by name. Each names at least one
    /// context type.
    pub intents: BTreeMap<String, IntentHandler>,
    /// Whether its pages get the desk's theme as CSS custom properties: unless `theme.inject` is
    /// `off`.
    pub themed: bool,
    /// The entry as the manifest has it.
    pub record: manifest_v1::App,
}

/// How an app describes itself to other FDC3 apps: the App Directory fields of its FDC3
/// `AppMetadata`, and its categories. Every image `src` is an absolute network URL.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    /// `version`.
    pub version: Option<String>,
    /// `tooltip`.
    pub tooltip: Option<String>,
    /// `description`.
    pub description: Option<String>,
    /// `categories` that have a name, without the spaces around it.
    pub categories: Vec<String>,
    /// `icons`.
    pub icons: Vec<Icon>,
    /// `screenshots`.
    pub screenshots: Vec<Screenshot>,
}

/// Where an app loads from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppSource {
    /// A network URL: https, or http on a loopback host.
    Remote(Url),
    /// A static bundle folder inside the manifest's folder, served by the runtime.
    Bundle {
        /// The folder, as a `file:` URL ending in `/`.
        root: Url,
        /// The entry page's path in the folder, with any query and fragment.
        entry: String,
    },
    /// Nowhere the desk knows of: an app of `type` `other`, which runs outside the desk and joins
    /// it over the local bridge. It has no window.
    Bridge,
}

impl AppSource {
    /// Whether the desk opens the app in windows of its own.
    #[must_use]
    pub const fn has_windows(&self) -> bool {
        !matches!(self, Self::Bridge)
    }
}

/// A named set of apps to open together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Workspace {
    /// `id`, unique in this manifest.
    pub id: WorkspaceId,
    /// Display title.
    pub title: String,
    /// The apps to open, in order. Each is in the manifest.
    pub apps: Vec<AppId>,
}
