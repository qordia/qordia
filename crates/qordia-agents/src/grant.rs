//! What one agent may do, and what each thing it asks for comes to.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use qordia_fdc3::{Given, Operation, is_user_channel};
use qordia_manifest::App;
use qordia_permissions::Command;
use qordia_types::agent_tool_v1::AgentTool;
use qordia_types::fdc3::{
    AddContextListenerRequestPayload, AppRequest, Fdc3EventType, IntentResult,
};
use qordia_types::manifest_v1::{ClipboardReach, DeskTool, ToolRisk};
use serde_json::{Map, Value};

use crate::catalogue::{Catalogue, Tool};
use crate::refusal::Refusal;

/// What an agent asks for, whichever API it asks through.
#[derive(Clone, Copy, Debug)]
pub enum Asked<'a> {
    /// The agent's own business, as for any app: its window, its state, its listeners.
    Own,
    /// A use of a tool.
    Tool(&'a Tool),
    /// Something that no tool covers, so no agent may do it.
    Never,
}

/// What an agent may do: the tools its manifest entry lists, and the context types it declares, on
/// the channels it declares them for.
#[derive(Clone, Debug)]
pub struct Grant {
    catalogue: Arc<Catalogue>,
    tools: BTreeSet<String>,
    /// The context types it listens for on the user channels.
    on_user_channels: BTreeSet<String>,
    /// Those it listens for on each app channel.
    on_app_channels: BTreeMap<String, BTreeSet<String>>,
}

impl Grant {
    /// What `app` may do with the tools in `catalogue`. `None` for an app that is no agent, which
    /// has no such rules.
    #[must_use]
    pub fn of(app: &App, catalogue: &Arc<Catalogue>) -> Option<Self> {
        let tools = &app.record.agent.as_ref()?.tools;
        let interop = app.record.interop.clone().unwrap_or_default();
        let on_user_channels = interop.user_channels.unwrap_or_default().listens_for;
        let mut on_app_channels: BTreeMap<_, BTreeSet<_>> = BTreeMap::new();
        for channel in interop.app_channels {
            let types = on_app_channels.entry(channel.id).or_default();
            types.extend(channel.listens_for);
        }
        Some(Self {
            catalogue: Arc::clone(catalogue),
            tools: tools.iter().cloned().collect(),
            on_user_channels: on_user_channels.into_iter().collect(),
            on_app_channels,
        })
    }

    /// The tools it may use now, by name.
    #[must_use]
    pub fn tools(&self) -> Vec<AgentTool> {
        let tools = self
            .tools
            .iter()
            .filter_map(|name| self.catalogue.tool(name));
        let usable = tools.filter(|tool| self.check(tool).is_ok());
        usable.filter_map(Tool::describe).collect()
    }

    /// Whether it may use `tool`: one it lists, that only reads.
    pub(crate) fn check(&self, tool: &Tool) -> Result<(), Refusal> {
        if !self.tools.contains(&tool.name) {
            return Err(Refusal::NotListed);
        }
        match tool.risk {
            ToolRisk::Read => Ok(()),
            ToolRisk::Change | ToolRisk::Irreversible => Err(Refusal::NeedsApproval),
        }
    }

    /// Whether it may know of other apps' windows, which `list_windows` gives.
    #[must_use]
    pub fn may_see_windows(&self) -> bool {
        matches!(self.desk(DeskTool::ListWindows), Asked::Tool(tool) if self.check(tool).is_ok())
    }

    /// What `call_tool` asks for with the tool `name` and `input`.
    #[must_use]
    pub fn call(&self, name: &str, input: &Map<String, Value>) -> Asked<'_> {
        if name == DeskTool::GetContext.to_string() {
            self.reading(input.get("channelId").and_then(Value::as_str))
        } else {
            self.named(name)
        }
    }

    fn named(&self, name: &str) -> Asked<'_> {
        self.catalogue.tool(name).map_or(Asked::Never, Asked::Tool)
    }

    /// What the platform command `command` asks for: nothing an agent may do, unless it is named
    /// here. `others` tells whether it is about more than the agent's own windows or state.
    #[must_use]
    pub fn command(&self, command: Command, others: bool) -> Asked<'_> {
        match command {
            Command::ListApps => self.desk(DeskTool::FindApps),
            Command::ListWindows => self.desk(DeskTool::ListWindows),
            Command::LaunchApp => self.desk(DeskTool::OpenApp),
            Command::Fdc3ChooseIntent => self.desk(DeskTool::RaiseIntent),
            Command::SaveWorkspace => self.desk(DeskTool::SaveWorkspace),
            Command::RestoreWorkspace => self.desk(DeskTool::RestoreWorkspace),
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
            // What it uses has rules of its own: see `call`.
            Command::CallTool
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
            | Command::WatchEvents => Asked::Own,
            _ => Asked::Never,
        }
    }

    /// What `operation` asks the desktop agent for.
    #[must_use]
    pub fn operation(&self, operation: Operation<'_>) -> Asked<'_> {
        match operation {
            Operation::Raise { to } => {
                let marked = to.and_then(|(app, intent)| self.catalogue.intent(app, intent));
                marked.map_or_else(|| self.desk(DeskTool::RaiseIntent), Asked::Tool)
            }
            Operation::Request(request) => self.request(request),
        }
    }

    /// What an FDC3 request asks for: nothing an agent may do, unless it is named here.
    fn request(&self, request: &AppRequest) -> Asked<'_> {
        match request {
            AppRequest::AddContextListenerRequest { payload, .. } => {
                let (AddContextListenerRequestPayload::Variant0 { channel_id, .. }
                | AddContextListenerRequestPayload::Variant1 { channel_id, .. }) = payload;
                self.listening(channel_id.as_deref())
            }
            AppRequest::AddEventListenerRequest { payload, .. } => match payload.type_ {
                Some(Fdc3EventType::UserChannelChanged) => Asked::Own,
                _ => self.listening(payload.channel_id.as_deref()),
            },
            AppRequest::GetCurrentContextRequest { payload, .. } => {
                self.reading(Some(&payload.channel_id))
            }
            AppRequest::GetOrCreateChannelRequest { payload, .. } => {
                self.listening(Some(&payload.channel_id))
            }
            AppRequest::FindInstancesRequest { .. }
            | AppRequest::FindIntentRequest { .. }
            | AppRequest::FindIntentsByContextRequest { .. }
            | AppRequest::GetAppMetadataRequest { .. } => self.desk(DeskTool::FindApps),
            AppRequest::BroadcastRequest { .. } | AppRequest::ClearContextRequest { .. } => {
                self.desk(DeskTool::ShareContext)
            }
            AppRequest::OpenRequest { .. } => self.desk(DeskTool::OpenApp),
            AppRequest::CloseRequest { .. }
            | AppRequest::ContextListenerUnsubscribeRequest { .. }
            | AppRequest::EventListenerUnsubscribeRequest { .. }
            | AppRequest::GetCurrentChannelRequest { .. }
            | AppRequest::GetInfoRequest { .. }
            | AppRequest::GetUserChannelsRequest { .. }
            | AppRequest::HeartbeatAcknowledgementRequest { .. }
            | AppRequest::JoinUserChannelRequest { .. }
            | AppRequest::LeaveCurrentChannelRequest { .. } => Asked::Own,
            _ => Asked::Never,
        }
    }

    /// Whether it may have `given`: a context of a type it declares for the channel, or the result
    /// of an intent it raised unless that is a channel, from an app whose user may paste what they
    /// copy there into any program. `reach` tells where that is, or `None` for an app that the desk
    /// does not have.
    #[must_use]
    pub fn may_have(
        &self,
        given: Given<'_>,
        reach: impl FnOnce(&str) -> Option<ClipboardReach>,
    ) -> bool {
        let (source, wanted) = match given {
            Given::Context {
                channel,
                context_type,
                source,
            } => (source, self.listens(channel, context_type)),
            Given::Result { source, result } => {
                (source, !matches!(result, IntentResult::Channel { .. }))
            }
            Given::Opening => return false,
        };
        wanted && reach(source) == Some(ClipboardReach::Allow)
    }

    /// Whether it declares `context_type`, or any type when `None`, for `channel`.
    fn listens(&self, channel: &str, context_type: Option<&str>) -> bool {
        let user = is_user_channel(channel).then_some(&self.on_user_channels);
        let mut types = user
            .into_iter()
            .chain(self.on_app_channels.get(channel))
            .flatten();
        types.any(|declared| context_type.is_none_or(|wanted| declared == wanted))
    }

    /// Reading `channel`, or the user channel it is on when `None`: a use of `get_context` on a
    /// user channel or an app channel that it declares.
    fn reading(&self, channel: Option<&str>) -> Asked<'_> {
        let declared =
            |channel| is_user_channel(channel) || self.on_app_channels.contains_key(channel);
        if channel.is_none_or(declared) {
            self.desk(DeskTool::GetContext)
        } else {
            Asked::Never
        }
    }

    /// Listening on `channel`, or getting it to do so: the agent's own business where it may read,
    /// as each context that then reaches it is judged and has a record of its own.
    fn listening(&self, channel: Option<&str>) -> Asked<'_> {
        match self.reading(channel) {
            Asked::Tool(tool) if self.check(tool).is_ok() => Asked::Own,
            asked => asked,
        }
    }

    fn desk(&self, tool: DeskTool) -> Asked<'_> {
        self.named(&tool.to_string())
    }
}
