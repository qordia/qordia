//! What each platform command comes to that an agent asks for.

use qordia_core::InstanceId;
use qordia_permissions::Command;
use qordia_types::NotificationRequest;
use qordia_types::manifest_v1::DeskTool;
use serde_json::Value;

use super::{Asked, Grant};

impl Grant {
    /// What the platform command `command` with `args` asks for, from the agent's instance `me`, whose
    /// window shares its frame with others if it `is_tab`: nothing an agent may do, unless it is named here.
    #[must_use]
    pub fn command(
        &self,
        command: Command,
        args: &Value,
        me: &InstanceId,
        is_tab: bool,
    ) -> Asked<'_> {
        // What moves a frame moves all in it.
        let moves_others = is_tab && matches!(command, Command::MoveWindow | Command::ResizeWindow);
        let others = moves_others || is_about_others(args, me);
        match command {
            Command::ListApps => self.desk(DeskTool::FindApps),
            Command::ListWindows => self.desk(DeskTool::ListWindows),
            Command::LaunchApp if !opens_plainly(args) => Asked::Never,
            Command::MoveWindow if args["group"] == true => Asked::Never,
            Command::LaunchApp => self.opening_app(args["appId"].as_str()),
            Command::Fdc3ChooseIntent => self.choosing(),
            Command::SaveWorkspace => self.desk(DeskTool::SaveWorkspace),
            Command::RestoreWorkspace => self.desk(DeskTool::RestoreWorkspace),
            // The notification center raises the intent of a button in its own name.
            Command::CreateNotification if has_buttons(args) => Asked::Never,
            Command::CreateNotification => self.desk(DeskTool::Notify),
            Command::CloseWindow
            | Command::FocusWindow
            | Command::MoveWindow
            | Command::ResizeWindow => {
                if others {
                    self.desk(DeskTool::ArrangeWindows)
                } else {
                    Asked::Own
                }
            }
            Command::GetState | Command::SetState | Command::DeleteState => {
                if others {
                    Asked::Never
                } else {
                    Asked::Own
                }
            }
            // What it uses has rules of its own: see `call` and `outside`.
            Command::CallTool
            | Command::CancelTool
            | Command::GatewayRead
            | Command::GatewaySend
            | Command::GatewayWrite
            | Command::ListEndpoints
            | Command::ListTools
            | Command::CurrentModule
            | Command::CurrentWindow
            // The desktop agent asks about each message.
            | Command::Fdc3Connect
            | Command::Fdc3Post
            | Command::GetManifest
            | Command::GetSavedState
            | Command::GetTheme
            | Command::GetToken
            | Command::GetUser
            | Command::KeepCopy
            | Command::SaveAppState
            // The user's keys, which its page left.
            | Command::SwitchTab
            | Command::WatchEvents => Asked::Own,
            _ => Asked::Never,
        }
    }
}

/// Whether `args` are about another window than `me`, or about state that apps share.
fn is_about_others(args: &Value, me: &InstanceId) -> bool {
    let is_other = |field, own| args.get(field).is_some_and(|it| !it.is_null() && it != own);
    is_other("instanceId", me.as_str()) || is_other("scope", "app")
}

/// Whether `args` open a window with nothing but its place and size. Its user does not see the rest in an
/// approval, such as a route, whose page may do something as it loads, and the desk's groups are theirs.
fn opens_plainly(args: &Value) -> bool {
    let mut args = args.as_object().into_iter().flatten();
    args.all(|(key, value)| {
        value.is_null() || matches!(key.as_str(), "appId" | "position" | "size")
    })
}

/// Whether the notification in `args` has buttons, or a context that modules may give it some for.
fn has_buttons(args: &Value) -> bool {
    let request = args.get("notification").cloned().unwrap_or_default();
    let request = serde_json::from_value::<NotificationRequest>(request);
    request.is_ok_and(|it| !(it.actions.is_empty() && it.context.is_empty()))
}
