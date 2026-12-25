//! What a use of a tool would do, as the person at the desk is asked about it.

use qordia_core::AppId;
use qordia_fdc3::Handler;
use qordia_permissions::Command;
use qordia_types::agent_tool_v1::ArrangeWindowsAction;
use qordia_types::fdc3::{AddContextListenerRequestPayload, AppRequest};
use serde_json::Value;

use crate::program::Program;

/// What an agent would do, most of it with a tool. What it names is as the agent gave it, so there may
/// be no such thing on the desk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    /// Come to the desk, in this program.
    Enter(Program),
    /// Look up the desk's apps.
    FindApps,
    /// Look up the open windows.
    ListWindows,
    /// Read what a channel holds.
    Read(String),
    /// Get what apps share on a channel from now on: on whichever user channel it joins, for `None`.
    Listen(Option<String>),
    /// Share a context on a channel.
    Share(String),
    /// Clear what a channel holds.
    Clear(String),
    /// Raise an intent at an app.
    Raise {
        /// The app.
        app: AppId,
        /// The intent.
        intent: String,
    },
    /// Open an app.
    Open(String),
    /// Change another app's window.
    Arrange {
        /// How.
        how: ArrangeWindowsAction,
        /// Its instance.
        window: String,
    },
    /// Save the desk as a workspace.
    Save(String),
    /// Save the desk over the workspace that has the name. [`Self::of_command`] does not know of it.
    Replace(String),
    /// Close the user's windows, and open a workspace.
    Restore(String),
    /// Show the user a notification.
    Notify,
    /// Use a tool of an MCP server.
    Outside {
        /// The server's endpoint.
        endpoint: String,
        /// The tool, by the server's name for it.
        tool: String,
    },
}

/// How much an act that is allowed until sign-out covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// The same again.
    Same,
    /// The same with whatever else the agent writes.
    AnyContent,
    /// The same done to any window.
    AnyWindow,
    /// The same from the same program.
    SameProgram,
}

impl Act {
    /// What the platform command `command` with `args` would do. `None` for one that is no tool's.
    #[must_use]
    pub fn of_command(command: Command, args: &Value) -> Option<Self> {
        let given = |field| text(args, field);
        let arrange = |how| Self::Arrange {
            how,
            window: given("instanceId"),
        };
        Some(match command {
            Command::ListApps => Self::FindApps,
            Command::ListWindows => Self::ListWindows,
            Command::LaunchApp => Self::Open(given("appId")),
            Command::MoveWindow => arrange(ArrangeWindowsAction::Move),
            Command::ResizeWindow => arrange(ArrangeWindowsAction::Resize),
            Command::FocusWindow => arrange(ArrangeWindowsAction::Focus),
            Command::CloseWindow => arrange(ArrangeWindowsAction::Close),
            Command::SaveWorkspace => Self::Save(given("name")),
            Command::RestoreWorkspace => Self::Restore(given("name")),
            Command::CreateNotification => Self::Notify,
            _ => return None,
        })
    }

    /// What `request` would do, whose intent, if it raises one, goes `to` there. `None` for one that
    /// is no tool's.
    #[must_use]
    pub fn of_request(request: &AppRequest, to: Option<Handler<'_>>) -> Option<Self> {
        Some(match request {
            AppRequest::FindInstancesRequest { .. }
            | AppRequest::FindIntentRequest { .. }
            | AppRequest::FindIntentsByContextRequest { .. }
            | AppRequest::GetAppMetadataRequest { .. } => Self::FindApps,
            AppRequest::GetCurrentContextRequest { payload, .. } => {
                Self::Read(payload.channel_id.clone())
            }
            AppRequest::AddContextListenerRequest { payload, .. } => {
                let (AddContextListenerRequestPayload::Variant0 { channel_id, .. }
                | AddContextListenerRequestPayload::Variant1 { channel_id, .. }) = payload;
                Self::Listen(channel_id.clone())
            }
            AppRequest::AddEventListenerRequest { payload, .. } => {
                Self::Listen(payload.channel_id.clone())
            }
            AppRequest::BroadcastRequest { payload, .. } => Self::Share(payload.channel_id.clone()),
            AppRequest::ClearContextRequest { payload, .. } => {
                Self::Clear(payload.channel_id.clone())
            }
            AppRequest::OpenRequest { payload, .. } => Self::Open(payload.app.app_id.clone()),
            AppRequest::RaiseIntentRequest { .. }
            | AppRequest::RaiseIntentForContextRequest { .. } => {
                match to {
                    Some(Handler { app, intent, .. }) => Self::Raise {
                        app: app.clone(),
                        intent: intent.to_owned(),
                    },
                    // The answer says which apps handle it.
                    None => Self::FindApps,
                }
            }
            _ => return None,
        })
    }

    /// What a person who allows it until they sign out allows with it. `None` for what they allow
    /// once only: to save a workspace again is to replace it, and a program that the desk cannot name
    /// could be any.
    #[must_use]
    pub const fn scope(&self) -> Option<Scope> {
        Some(match self {
            Self::Save(_) | Self::Enter(Program { path: None, .. }) => return None,
            Self::Enter(_) => Scope::SameProgram,
            Self::FindApps
            | Self::ListWindows
            | Self::Read(_)
            | Self::Listen(_)
            | Self::Clear(_)
            | Self::Replace(_)
            | Self::Restore(_) => Scope::Same,
            Self::Share(_)
            | Self::Raise { .. }
            | Self::Open(_)
            | Self::Notify
            | Self::Outside { .. } => Scope::AnyContent,
            Self::Arrange { .. } => Scope::AnyWindow,
        })
    }

    /// The program that comes to the desk, if one does.
    #[must_use]
    pub const fn program(&self) -> Option<&Program> {
        match self {
            Self::Enter(program) => Some(program),
            _ => None,
        }
    }

    /// Whether a person who allows `self` until they sign out allows `other` too, as its scope says.
    pub(crate) fn covers(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Arrange { how: allowed, .. }, Self::Arrange { how, .. }) => allowed == how,
            (Self::Enter(allowed), Self::Enter(program)) => allowed.path == program.path,
            (allowed, asked) => allowed == asked,
        }
    }
}

/// The text at `field` of `args`, or none of it, which names nothing.
fn text(args: &Value, field: &str) -> String {
    let given = args.get(field).and_then(Value::as_str);
    given.unwrap_or_default().to_owned()
}
