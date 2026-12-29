//! What one agent may do, and what each thing it asks for comes to.

mod outside;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use qordia_core::InstanceId;
use qordia_fdc3::{Given, Handler, is_user_channel, user_channels};
use qordia_manifest::App;
use qordia_permissions::Command;
use qordia_types::NotificationRequest;
use qordia_types::agent_tool_v1::AgentTool;
use qordia_types::fdc3::{
    AddContextListenerRequestPayload, AppRequest, Fdc3EventType, IntentResult,
};
use qordia_types::manifest_v1::{ClipboardReach, DeskTool, ToolRisk};
use serde_json::{Map, Value};

use crate::approvals::{Approving, Permit};
use crate::catalogue::{Catalogue, Does, Tool};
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
    approving: Approving,
    /// Whether the person at the desk stopped the agent, so that it may use nothing any more.
    stopped: bool,
    tools: BTreeSet<String>,
    /// The ids of the endpoints it may call.
    endpoints: BTreeSet<String>,
    /// The context types it listens for on the user channels.
    on_user_channels: BTreeSet<String>,
    /// Those it listens for on each app channel.
    on_app_channels: BTreeMap<String, BTreeSet<String>>,
}

impl Grant {
    /// What `app` may do with the tools in `catalogue`, on a desk whose user approves as `approving`
    /// says. `None` for an app that is no agent, which has no such rules.
    #[must_use]
    pub fn of(app: &App, catalogue: &Arc<Catalogue>, approving: Approving) -> Option<Self> {
        let agent = app.record.agent.as_ref()?;
        let interop = app.record.interop.clone().unwrap_or_default();
        let on_user_channels = interop.user_channels.unwrap_or_default().listens_for;
        let mut on_app_channels: BTreeMap<_, BTreeSet<_>> = BTreeMap::new();
        for channel in interop.app_channels {
            let types = on_app_channels.entry(channel.id).or_default();
            types.extend(channel.listens_for);
        }
        Some(Self {
            catalogue: Arc::clone(catalogue),
            approving,
            stopped: false,
            tools: agent.tools.iter().cloned().collect(),
            endpoints: agent.endpoints.iter().cloned().collect(),
            on_user_channels: on_user_channels.into_iter().collect(),
            on_app_channels,
        })
    }

    /// The same for an agent that the person at the desk stopped: it may use no tool, and is given
    /// nothing.
    #[must_use]
    pub fn stopped(self) -> Self {
        Self {
            stopped: true,
            ..self
        }
    }

    /// How a program of the agent's may come to the desk. A desk with nobody to ask lets it in, where it
    /// can only read, as what needs approval is refused.
    #[must_use]
    pub const fn entering(&self) -> Permit {
        let Approving {
            person, lasting, ..
        } = self.approving;
        if person {
            Permit::Ask { lasting }
        } else {
            Permit::Go
        }
    }

    /// Whether an agent's program may call `command` before the person has let it in.
    #[must_use]
    pub const fn at_door(command: Command) -> bool {
        matches!(command, Command::ListTools | Command::CancelTool)
    }

    /// The tools it may use now, by name, without `get_context` if there is nothing it may read.
    #[must_use]
    pub fn tools(&self) -> Vec<AgentTool> {
        let reads = self.readable();
        self.tools
            .iter()
            .filter_map(|name| self.catalogue.tool(name))
            .filter(|tool| self.may_use(tool))
            .filter(|tool| !reads.is_empty() || !tool.reads_context())
            .filter_map(|tool| tool.describe(&reads))
            .collect()
    }

    /// The channels whose contexts it listens for.
    fn readable(&self) -> BTreeSet<&str> {
        let user = user_channels().iter().map(|channel| channel.id);
        let app = self.on_app_channels.keys().map(String::as_str);
        user.chain(app)
            .filter(|channel| self.listens(channel, None))
            .collect()
    }

    /// The tool `name`, if it may still use that, perhaps once a person approves.
    #[must_use]
    pub fn usable(&self, name: &str) -> Option<&Tool> {
        self.catalogue.tool(name).filter(|tool| self.may_use(tool))
    }

    /// How it may use `tool`, which it must list.
    pub(crate) fn check(&self, tool: &Tool) -> Result<Permit, Refusal> {
        if self.stopped {
            return Err(Refusal::Stopped);
        }
        if !self.tools.contains(&tool.name) {
            return Err(Refusal::NotListed);
        }
        match tool.risk {
            ToolRisk::Read if !self.approving.reads => Ok(Permit::Go),
            _ if !self.approving.person => Err(Refusal::NeedsApproval),
            risk => Ok(Permit::Ask {
                lasting: self.approving.lasting && risk != ToolRisk::Irreversible,
            }),
        }
    }

    /// Whether it may know of other apps' windows at any time, which `list_windows` gives.
    #[must_use]
    pub fn may_see_windows(&self) -> bool {
        matches!(self.desk(DeskTool::ListWindows), Asked::Tool(tool)
            if self.check(tool) == Ok(Permit::Go))
    }

    /// Whether a person approves what it reads too.
    #[must_use]
    pub const fn asks_to_read(&self) -> bool {
        self.approving.reads
    }

    /// What `call_tool` asks for with the tool `name` and `input`.
    #[must_use]
    pub fn call(&self, name: &str, input: &Map<String, Value>) -> Asked<'_> {
        if name == DeskTool::GetContext.to_string() {
            return self.reading(input.get("channelId").and_then(Value::as_str));
        }
        match self.named(name) {
            // Only the gateway calls it: see `outside`.
            Asked::Tool(tool) if matches!(tool.does, Does::Outside) => Asked::Never,
            asked => asked,
        }
    }

    fn named(&self, name: &str) -> Asked<'_> {
        self.catalogue.tool(name).map_or(Asked::Never, Asked::Tool)
    }

    /// What the platform command `command` with `args` asks for, from the agent's instance `me`:
    /// nothing an agent may do, unless it is named here.
    #[must_use]
    pub fn command(&self, command: Command, args: &Value, me: &InstanceId) -> Asked<'_> {
        let others = is_about_others(args, me);
        match command {
            Command::ListApps => self.desk(DeskTool::FindApps),
            Command::ListWindows => self.desk(DeskTool::ListWindows),
            // The desk's groups are its user's.
            Command::LaunchApp if !args["snapTo"].is_null() => Asked::Never,
            Command::MoveWindow if args["group"] == true => Asked::Never,
            Command::LaunchApp => self.desk(DeskTool::OpenApp),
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
            | Command::WatchEvents => Asked::Own,
            _ => Asked::Never,
        }
    }

    /// What an FDC3 request asks for: nothing an agent may do, unless it is named here. Its intent, if
    /// it raises one, goes `to` there.
    #[must_use]
    pub fn request(&self, request: &AppRequest, to: Option<Handler<'_>>) -> Asked<'_> {
        match request {
            AppRequest::RaiseIntentRequest { .. }
            | AppRequest::RaiseIntentForContextRequest { .. } => self.raising(to),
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
                self.opening(&payload.channel_id)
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
        wanted && !self.stopped && reach(source) == Some(ClipboardReach::Allow)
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

    /// Listening on `channel`: the agent's own business where it may read at any time, as each context
    /// that then reaches it is judged and has a record of its own.
    fn listening(&self, channel: Option<&str>) -> Asked<'_> {
        match self.reading(channel) {
            Asked::Tool(tool) if self.check(tool) == Ok(Permit::Go) => Asked::Own,
            asked => asked,
        }
    }

    /// Getting the app channel `channel`, which gives the agent nothing on it: its own business where
    /// it may read or share.
    fn opening(&self, channel: &str) -> Asked<'_> {
        match self.reading(Some(channel)) {
            Asked::Tool(tool) if self.may_use(tool) || self.may(DeskTool::ShareContext) => {
                Asked::Own
            }
            asked => asked,
        }
    }

    /// Raising an intent that goes `to` there: a use of the tool that its app marks it as, unless that
    /// only reads and the raise would start the app.
    fn raising(&self, to: Option<Handler<'_>>) -> Asked<'_> {
        let Some(Handler { app, intent, runs }) = to else {
            // Its answer tells the agent which apps handle the intent.
            return if self.asks_to_read() {
                self.desk(DeskTool::RaiseIntent)
            } else {
                self.choosing()
            };
        };
        let marked = self.catalogue.intent(app, intent);
        let marked = marked.filter(|tool| runs || tool.may_start_its_app());
        marked.map_or_else(|| self.desk(DeskTool::RaiseIntent), Asked::Tool)
    }

    /// A raise that leaves the user a choice of apps, or having them choose: the agent's own business
    /// where it may raise any intent, as the raise that follows is judged.
    fn choosing(&self) -> Asked<'_> {
        match self.desk(DeskTool::RaiseIntent) {
            Asked::Tool(tool) if self.may_use(tool) => Asked::Own,
            asked => asked,
        }
    }

    /// Whether it may use `tool`, perhaps once a person approves.
    fn may_use(&self, tool: &Tool) -> bool {
        self.check(tool).is_ok()
    }

    fn may(&self, tool: DeskTool) -> bool {
        matches!(self.desk(tool), Asked::Tool(tool) if self.may_use(tool))
    }

    fn desk(&self, tool: DeskTool) -> Asked<'_> {
        self.named(&tool.to_string())
    }
}

/// Whether `args` are about another window than `me`, or about state that apps share.
fn is_about_others(args: &Value, me: &InstanceId) -> bool {
    let is_other = |field, own| args.get(field).is_some_and(|it| !it.is_null() && it != own);
    is_other("instanceId", me.as_str()) || is_other("scope", "app")
}

/// Whether the notification in `args` has buttons, or a context that modules may give it some for.
fn has_buttons(args: &Value) -> bool {
    let request = args.get("notification").cloned().unwrap_or_default();
    let request = serde_json::from_value::<NotificationRequest>(request);
    request.is_ok_and(|it| !(it.actions.is_empty() && it.context.is_empty()))
}
