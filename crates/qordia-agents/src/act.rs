//! What a use of a tool would do, as the person at the desk is asked about it.

use qordia_core::AppId;
use qordia_types::agent_tool_v1::ArrangeWindowsAction;
use qordia_types::fdc3::AppRequest;
use serde_json::{Map, Value};

use crate::native::NativeUse;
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
        /// The app's program, if it is a native one.
        native: Option<NativeUse>,
    },
    /// Open an app.
    Open {
        /// The app.
        app: String,
        /// Its program, if it is a native one.
        native: Option<NativeUse>,
    },
    /// Change another app's window.
    Arrange {
        /// How.
        how: ArrangeWindowsAction,
        /// Its instance.
        window: String,
    },
    /// Save the desk as a workspace.
    Save(String),
    /// Save the desk over the workspace that has the name, which [`Grant::act_of_command`](crate::Grant::act_of_command)
    /// does not know of.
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
    /// What a person who allows it until they sign out allows with it. `None` for what they allow
    /// once only: to save a workspace again is to replace it, a program that the desk cannot name could
    /// be any, and a native app runs on their computer.
    #[must_use]
    pub const fn scope(&self) -> Option<Scope> {
        Some(match self {
            Self::Save(_)
            | Self::Enter(Program { path: None, .. })
            | Self::Raise {
                native: Some(_), ..
            }
            | Self::Open {
                native: Some(_), ..
            } => return None,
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
            | Self::Open { .. }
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

    /// The native app's program that it has run, if it does.
    #[must_use]
    pub const fn native(&self) -> Option<&NativeUse> {
        match self {
            Self::Raise { native, .. } | Self::Open { native, .. } => native.as_ref(),
            _ => None,
        }
    }

    /// Whether a person who allows `self` until they sign out allows `other` too, as its scope says.
    pub(crate) fn covers(&self, other: &Self) -> bool {
        let same = match (self, other) {
            (Self::Arrange { how: allowed, .. }, Self::Arrange { how, .. }) => allowed == how,
            (Self::Enter(allowed), Self::Enter(program)) => allowed.path == program.path,
            (allowed, asked) => allowed == asked,
        };
        same && self.scope().is_some()
    }
}

/// The context that `request` sends to other apps, with the metadata that its sender gives with it.
#[must_use]
pub fn context_of(request: &AppRequest) -> Option<(&Map<String, Value>, Option<&Value>)> {
    let (context, metadata) = match request {
        AppRequest::BroadcastRequest { payload, .. } => (&payload.context, &payload.metadata),
        AppRequest::OpenRequest { payload, .. } => (payload.context.as_ref()?, &payload.metadata),
        AppRequest::RaiseIntentRequest { payload, .. } => (&payload.context, &payload.metadata),
        AppRequest::RaiseIntentForContextRequest { payload, .. } => {
            (&payload.context, &payload.metadata)
        }
        _ => return None,
    };
    Some((context.0.as_object()?, metadata.as_deref()))
}
