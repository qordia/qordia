//! The IPC commands, and who may call each.

use qordia_manifest::Permission as Needs;
use strum::{EnumString, IntoStaticStr, VariantArray};

use self::Grant::Listed;

/// An IPC command the platform exposes to apps: the one list of them. The Tauri adapter's
/// build script generates an `allow-<command>` permission for each.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    EnumString,
    IntoStaticStr,
    VariantArray,
)]
#[strum(serialize_all = "snake_case")]
pub enum Command {
    /// List the desk's apps.
    ListApps,
    /// List the categories of the desk's apps.
    ListCategories,
    /// Launch an app.
    LaunchApp,
    /// Connect the window's FDC3 agent proxy to the desktop agent.
    Fdc3Connect,
    /// Send one FDC3 message to the desktop agent.
    Fdc3Post,
    /// Ask the user which app should handle a raised intent.
    Fdc3ChooseIntent,
    /// Close a window: the calling one, as `window.close()` does in a browser, or another.
    CloseWindow,
    /// Give the user's answer to an intent choice the calling module was asked.
    AnswerChoice,
    /// Start or stop asking the user the desk's intent choices, as its resolver module.
    ListenChoices,
    /// Start or stop being asked about broadcasts, as one of the calling module's interceptors.
    ListenInterceptor,
    /// Say whether to deliver a broadcast the calling module's interceptor was asked about.
    AnswerInterceptor,
    /// Read the calling app's entry in the desk's manifest.
    GetManifest,
    /// List the tools that the calling agent may use.
    ListTools,
    /// Use a tool, as an agent.
    CallTool,
    /// Give up on a use of a tool that waits for the user, or on a request to a model or MCP server.
    CancelTool,
    /// List the models and MCP servers that the calling agent may call.
    ListEndpoints,
    /// Give a part of the body of a request to a model or MCP server, before the request is sent.
    GatewayWrite,
    /// Send a request to a model or MCP server, as an agent.
    GatewaySend,
    /// Read on in the reply to one.
    GatewayRead,
    /// Describe the calling window.
    CurrentWindow,
    /// List the open windows the app may control.
    ListWindows,
    /// Move a window.
    MoveWindow,
    /// Resize a window.
    ResizeWindow,
    /// Move and resize the calling module's window at once.
    PlaceWindow,
    /// Say that the calling module's page has drawn at the size its window was placed at.
    SettleWindow,
    /// Bring a window to the front.
    FocusWindow,
    /// Minimise a window.
    MinimizeWindow,
    /// Maximise a window.
    MaximizeWindow,
    /// Put a window back that is minimised or maximised.
    RestoreWindow,
    /// Snap a window to another.
    SnapWindow,
    /// Take a window out of the group it is snapped to.
    UnsnapWindow,
    /// Make a window a tab of the frame of another.
    TabWindow,
    /// Take a window out of the frame it shares.
    UntabWindow,
    /// Go from the calling window, a tab in front, to another tab of its frame, or to the tabs themselves.
    SwitchTab,
    /// Put an app's window, or a program, on a user channel, or on none.
    JoinChannel,
    /// List the programs on the desk that could go on a user channel.
    ListPrograms,
    /// Show or hide a window: the calling module's, or the one of an app that it names.
    ShowWindow,
    /// List the monitors, for a module to place its window.
    ListMonitors,
    /// Keep a strip along an edge of the primary monitor for the calling module's window while it
    /// shows, or give it back.
    ReserveEdge,
    /// Show the user a notification.
    CreateNotification,
    /// Start or stop hearing of the notifications to show, as the desk's notification center.
    ListenNotifications,
    /// Show a notification the desk's notification center was given as the operating system's.
    ShowOnSystem,
    /// Keep what the user copied in the calling window, whose copies stay in the desk.
    KeepCopy,
    /// Read what the user copied last, if they may paste it in the calling window.
    KeptCopy,
    /// Describe the calling module, or answer `null` to an app.
    CurrentModule,
    /// Describe what the desk is doing, for a developer, on a desk started with `--dev`.
    InspectDesk,
    /// List the commands the desk's modules contribute.
    ListCommands,
    /// Start or stop handling one of the calling module's commands.
    ListenCommand,
    /// Run a command that a module contributes.
    RunCommand,
    /// List the dock items the desk's modules contribute.
    ListDockItems,
    /// Read one of the calling module's settings.
    GetSetting,
    /// Give one of the calling module's settings the user's value, or take it back.
    SetSetting,
    /// List every setting of the desk, with its value for the user and where it comes from.
    ListSettings,
    /// Give any setting of the desk the user's value, or take it back.
    SetAnySetting,
    /// List every command of the desk, with the key that runs it for the user.
    ListShortcuts,
    /// Give a command the user's key, or take it back.
    SetShortcut,
    /// Read the desk's look: its theme, resolved for the mode it shows.
    GetTheme,
    /// Pick the user's mode: light, dark, or following the system.
    SetThemeMode,
    /// Read the strings the desk gives the module, in the user's locale.
    GetStrings,
    /// Hear what happens to the windows the app may control.
    WatchEvents,
    /// Read the value of a state key.
    GetState,
    /// Change the value of a state key.
    SetState,
    /// Delete the value of a state key.
    DeleteState,
    /// Give the state a window gets back when it is restored.
    SaveAppState,
    /// Read the state the window was restored with.
    GetSavedState,
    /// Save the desk as a workspace.
    SaveWorkspace,
    /// Close every window, and open a workspace.
    RestoreWorkspace,
    /// List the saved workspaces.
    ListWorkspaces,
    /// Delete a saved workspace.
    DeleteWorkspace,
    /// Choose the workspace the desk opens with when it has no last session.
    SetDefaultWorkspace,
    /// Give the team a workspace.
    PublishWorkspace,
    /// Take a workspace back from the team.
    UnpublishWorkspace,
    /// Get an access token for a service.
    GetToken,
    /// Learn who is signed in.
    GetUser,
    /// Read the state of the user's session.
    GetSession,
    /// Sign the user in.
    SignIn,
    /// Give up a sign-in.
    CancelSignIn,
    /// Sign the user out of the desk.
    SignOut,
}

impl Command {
    /// Every command.
    pub const ALL: &[Self] = Self::VARIANTS;

    /// The command's IPC name: its own in snake case.
    #[must_use]
    pub fn name(self) -> &'static str {
        self.into()
    }

    /// The command with this IPC name.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        name.parse().ok()
    }
}

/// Who may call a command.
pub(crate) enum Grant {
    /// Every app and module: the FDC3 API, the standard contract between a desktop agent and
    /// its apps, the windows [`check_window`](crate::check_window) allows, and the state
    /// [`check_state`](crate::check_state) does.
    Everyone,
    /// Every app, but no module: what concerns an app's own window and manifest entry, the user
    /// and access tokens. Modules learn nothing of the user.
    Apps,
    /// Every app whose manifest entry has an `agent` section: the tools of agents.
    Agents,
    /// Every module, but no app: what concerns a module's own window and settings, the session,
    /// and the commands and dock items the desk's modules contribute.
    Modules,
    /// Apps and modules granted this permission.
    Listed(Needs),
}

impl Command {
    /// Who may call it.
    pub(crate) const fn grant(self) -> Grant {
        match self {
            Self::ListApps | Self::ListCategories | Self::LaunchApp => Listed(Needs::AppsLaunch),
            Self::SignOut => Listed(Needs::AuthSignOut),
            Self::JoinChannel | Self::ListPrograms => Listed(Needs::ChannelsManage),
            Self::SaveWorkspace
            | Self::RestoreWorkspace
            | Self::ListWorkspaces
            | Self::DeleteWorkspace
            | Self::SetDefaultWorkspace => Listed(Needs::WorkspacesManage),
            Self::PublishWorkspace | Self::UnpublishWorkspace => Listed(Needs::WorkspacesPublish),
            Self::AnswerChoice | Self::ListenChoices => Listed(Needs::IntentsResolve),
            Self::ListenInterceptor | Self::AnswerInterceptor => Listed(Needs::BroadcastsIntercept),
            Self::ListenNotifications | Self::ShowOnSystem => Listed(Needs::NotificationsManage),
            Self::InspectDesk => Listed(Needs::DeskInspect),
            Self::ReserveEdge => Listed(Needs::ScreenReserve),
            Self::ListSettings | Self::SetAnySetting | Self::ListShortcuts | Self::SetShortcut => {
                Listed(Needs::SettingsManage)
            }
            Self::SignIn | Self::CancelSignIn => Listed(Needs::AuthSignIn),
            Self::CurrentWindow
            | Self::GetManifest
            | Self::GetSavedState
            | Self::GetToken
            | Self::GetUser
            | Self::SaveAppState
            | Self::SwitchTab => Grant::Apps,
            Self::PlaceWindow
            | Self::SettleWindow
            | Self::GetSession
            | Self::ListMonitors
            | Self::ListCommands
            | Self::ListenCommand
            | Self::RunCommand
            | Self::ListDockItems
            | Self::GetSetting
            | Self::SetSetting
            | Self::GetStrings => Grant::Modules,
            Self::CreateNotification
            | Self::KeepCopy
            | Self::KeptCopy
            | Self::CurrentModule
            | Self::Fdc3Connect
            | Self::Fdc3Post
            | Self::Fdc3ChooseIntent
            | Self::WatchEvents
            | Self::GetState
            | Self::SetState
            | Self::DeleteState
            | Self::GetTheme
            | Self::SetThemeMode => Grant::Everyone,
            _ if self.is_for_any_window() => Grant::Everyone,
            // The tools of agents and their gateway. A test has the list, so that no other command gets
            // here for want of an arm.
            _ => Grant::Agents,
        }
    }

    /// Whether it lists the windows of apps, or changes the one that it names.
    const fn is_for_any_window(self) -> bool {
        matches!(
            self,
            Self::ListWindows
                | Self::CloseWindow
                | Self::FocusWindow
                | Self::MaximizeWindow
                | Self::MinimizeWindow
                | Self::MoveWindow
                | Self::ResizeWindow
                | Self::RestoreWindow
                | Self::ShowWindow
                | Self::SnapWindow
                | Self::TabWindow
                | Self::UnsnapWindow
                | Self::UntabWindow
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_is_found_by_its_own_name() {
        for &command in Command::ALL {
            assert_eq!(Command::named(command.name()), Some(command));
        }
        assert_eq!(Command::named("format_disk"), None);
    }
}
