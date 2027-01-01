//! What calls answer with.

use qordia_auth::AccessToken;
use qordia_manifest::App;
use qordia_types::agent_tool_v1::{AgentTool, FoundApps, OpenWindows, OpenedApp, ToolContext};
use qordia_types::desk_setting_changed_v1::SettingInfo;
use qordia_types::desk_snapshot_v1::DeskSnapshot;
use qordia_types::fdc3::AppMetadata;
use qordia_types::monitor_v1::Monitor;
use qordia_types::placed_window_v1::PlacedWindow;
use qordia_types::programs_changed_v1::ProgramInfo;
use qordia_types::session_v1::SessionState;
use qordia_types::shortcut_info_v1::ShortcutInfo;
use qordia_types::theme_changed_v1::ThemeState;
use qordia_types::windows_v1 as wire;
use qordia_types::{
    CategoryInfo, CommandInfo, DockItemInfo, GatewayEndpoint, GatewayReply, KeptCopy, ModuleInfo,
    PlatformError, StringsInfo, User, WorkspaceInfo, manifest_v1,
};
use serde::{Serialize, Serializer};
use serde_json::Value;

use super::choosing::Chosen;

/// An app of the desk: as FDC3 describes it, and what FDC3's metadata has no field for.
#[derive(Clone, Debug, Serialize)]
pub struct DeskApp {
    #[serde(flatten)]
    metadata: AppMetadata,
    /// Those its manifest entry gives.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    categories: Vec<String>,
    /// Whether it is a program on this computer.
    #[serde(skip_serializing_if = "core::ops::Not::not")]
    native: bool,
    /// Why its program cannot start here, if so.
    #[serde(skip_serializing_if = "Option::is_none")]
    unavailable: Option<String>,
}

impl DeskApp {
    pub(super) fn of(app: &App, unavailable: Option<String>) -> Self {
        Self {
            metadata: qordia_fdc3::app_metadata(app),
            categories: app.listing.categories.clone(),
            native: app.source.is_native(),
            unavailable,
        }
    }
}

/// What a call answers with, as JSON.
#[derive(Clone, Debug, Serialize)]
#[serde(untagged)]
pub enum Answer {
    /// `null`: the runtime has passed it on. What comes of it arrives as a message or an event.
    Passed,
    /// `list_apps`.
    Apps(Vec<DeskApp>),
    /// `list_categories`.
    Categories(Vec<CategoryInfo>),
    /// `list_programs`.
    Programs(Vec<ProgramInfo>),
    /// `get_manifest`.
    Manifest(Box<manifest_v1::App>),
    /// `launch_app` and `current_window`.
    Window(wire::WindowInfo),
    /// `launch_app` for a native app.
    Started(wire::StartedApp),
    /// `list_windows`.
    Windows(Vec<wire::WindowInfo>),
    /// `get_token`.
    Token(#[serde(serialize_with = "expose")] AccessToken),
    /// `get_user`.
    User(User),
    /// `get_session`: `null` on a desk users do not sign in to.
    Session(Option<SessionState>),
    /// `get_state` and `get_saved_state`: `null` when there is none. `gateway_read`: the next bytes of the
    /// reply, as Base64, or `null` at its end.
    Value(Option<Value>),
    /// `list_workspaces`.
    Workspaces(Vec<WorkspaceInfo>),
    /// `current_module`: `null` for an app.
    Module(Option<ModuleInfo>),
    /// `list_monitors`, the primary one first.
    Monitors(Vec<Monitor>),
    /// `fdc3_choose_intent`: `null` when the user cancelled.
    Choice(Option<Chosen>),
    /// `create_notification`: the notification's id.
    Notification(String),
    /// `show_on_system`: whether the operating system shows it; `reserve_edge`: whether the desk
    /// keeps strips along the edges of the screen at all.
    Whether(bool),
    /// `place_window`.
    Placed(PlacedWindow),
    /// `kept_copy`: `null` when there is none for the window.
    Copy(Option<KeptCopy>),
    /// `list_commands`.
    Commands(Vec<CommandInfo>),
    /// `list_dock_items`.
    DockItems(Vec<DockItemInfo>),
    /// `inspect_desk`.
    Desk(Box<DeskSnapshot>),
    /// `get_theme`.
    Theme(Box<ThemeState>),
    /// `list_settings`.
    Settings(Vec<SettingInfo>),
    /// `list_shortcuts`.
    Shortcuts(Vec<ShortcutInfo>),
    /// `get_strings`.
    Strings(Box<StringsInfo>),
    /// `list_tools`.
    Tools(Vec<AgentTool>),
    /// `list_endpoints`.
    Endpoints(Vec<GatewayEndpoint>),
    /// `call_tool` for `find_apps`, and for `raise_intent` when several apps handle the intent.
    Found(FoundApps),
    /// The tool `open_app`, for a native app that does not speak FDC3.
    Opened(OpenedApp),
    /// `call_tool` for `list_windows`.
    OpenWindows(OpenWindows),
    /// `call_tool` for `get_context` and for an intent.
    Context(ToolContext),
    /// `gateway_send`.
    Reply(GatewayReply),
}

/// Writes a token, for the app that asked for it.
fn expose<S: Serializer>(token: &AccessToken, out: S) -> Result<S::Ok, S::Error> {
    out.serialize_str(token.expose())
}

/// Takes the answer to a call.
pub type Reply = Box<dyn FnOnce(Result<Answer, PlatformError>) + Send>;
