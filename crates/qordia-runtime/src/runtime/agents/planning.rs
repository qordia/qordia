//! What an agent's call comes to: a platform command, or a request to the desktop agent in the
//! agent's name, as `window.fdc3` would make it, so the same rules hold. It is worked out before the
//! user is asked about it, so what they approve is what runs.

use std::ops::ControlFlow::{self, Break, Continue};

use qordia_agents::{Act, Asked, Does, Grant, Refusal, Tool};
use qordia_audit::TraceId;
use qordia_core::{AppId, InstanceId};
use qordia_fdc3::Handler;
use qordia_manifest::AppSource;
use qordia_permissions::Command;
use qordia_types::agent_tool_v1::{
    ArrangeWindows, ArrangeWindowsAction, FindApps, GetContext, ListWindows, Notify, OpenApp,
    RaiseIntent, RestoreWorkspace, SaveWorkspace, ShareContext,
};
use qordia_types::fdc3::{
    AppIdentifier, AppProvidableContextMetadata, AppRequest, AppRequestMeta,
    BroadcastRequestPayload, Context, GetCurrentContextRequestPayload, OpenRequestPayload,
    RaiseIntentRequestPayload, RequestUuid, Timestamp,
};
use qordia_types::manifest_v1::DeskTool;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::Asker;
use super::tool_calls::handles;
use crate::error::RuntimeError;
use crate::runtime::Runtime;
use crate::runtime::answers::Answer;
use crate::runtime::calls::{need, read};

/// The input of an intent's tool.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IntentInput {
    context: Map<String, Value>,
}

/// What an agent's call does.
pub(in crate::runtime) enum Plan {
    /// Runs this command with these arguments.
    Run(Command, Value),
    /// The same for a command that the agent called itself, whose answer it gets as any app does.
    Own(Command, Value),
    /// Looks up the apps that handle this.
    Find(FindApps),
    /// Reads what a channel holds.
    Read(GetCurrentContextRequestPayload),
    /// Has the desktop agent answer this request, which does what the act says.
    Ask(Box<AppRequest>, Act),
}

impl Plan {
    /// Has the desktop agent answer `request` of the agent that has `grant`, whose intent, if it raises
    /// one, goes `to` there.
    fn ask(grant: &Grant, request: AppRequest, to: Option<Handler<'_>>) -> Result<Self, Refusal> {
        let act = grant.act_of_request(&request, to)?;
        Ok(Self::Ask(Box::new(request), act))
    }

    /// What it does for the agent that has `grant`, for the user to approve.
    pub(super) fn act(&self, grant: &Grant) -> Result<Act, Refusal> {
        match self {
            Self::Run(command, args) | Self::Own(command, args) => {
                grant.act_of_command(*command, args)
            }
            Self::Find(_) => Ok(Act::FindApps),
            Self::Read(payload) => Ok(Act::Read(payload.channel_id.clone())),
            Self::Ask(_, act) => Ok(act.clone()),
        }
    }

    /// The same, with the trace id `trace`, if any, on the context that it sends.
    pub(super) fn traced(mut self, trace: Option<TraceId>) -> Self {
        let (Self::Ask(request, _), Some(trace)) = (&mut self, trace) else {
            return self;
        };
        let metadata = match &mut **request {
            AppRequest::BroadcastRequest { payload, .. } => &mut payload.metadata,
            AppRequest::OpenRequest { payload, .. } => &mut payload.metadata,
            AppRequest::RaiseIntentRequest { payload, .. } => &mut payload.metadata,
            _ => return self,
        };
        *metadata = Some(AppProvidableContextMetadata(
            json!({ "traceId": trace.to_string() }),
        ));
        self
    }
}

impl Runtime {
    /// What `asker` does with `tool` and `input`. Breaks with the answer to an intent that several
    /// apps handle: it goes nowhere until the agent names one.
    pub(super) fn plan(
        &self,
        asker: Asker<'_>,
        tool: &Tool,
        input: &Value,
    ) -> Result<ControlFlow<Answer, Plan>, RuntimeError> {
        match &tool.does {
            Does::Desk(desk) => self.plan_desk(asker, tool, *desk, input),
            Does::Intent {
                app,
                intent,
                contexts,
                ..
            } => {
                let IntentInput { context } = read(input)?;
                let given = type_of(&context)?;
                if !contexts.iter().any(|takes| takes == given) {
                    let takes = contexts.join("`, `");
                    let error =
                        format!("`context.type` is `{given}`, and the tool takes `{takes}`");
                    return Err(RuntimeError::BadCall(error));
                }
                let (raise, runs) = self.raise(app, intent, context)?;
                if !runs && !tool.may_start_its_app() {
                    return Err(RuntimeError::NotRunning(app.clone()));
                }
                let to = Handler { app, intent, runs };
                Ok(Continue(Plan::ask(asker.grant, raise, Some(to))?))
            }
            // Only the gateway uses it, so no grant gives it for a call.
            Does::Outside => Err(Refusal::NotForAgents.into()),
        }
    }

    /// `raise_intent`.
    fn plan_raise(
        &self,
        asker: Asker<'_>,
        tool: &Tool,
        wanted: RaiseIntent,
    ) -> Result<ControlFlow<Answer, Plan>, RuntimeError> {
        let RaiseIntent {
            app_id,
            context,
            intent,
        } = wanted;
        let handled = FindApps {
            context_type: Some(type_of(&context)?.to_owned()),
            intent: Some(intent.clone()),
        };
        let named = |id: &AppId| app_id.as_ref().is_none_or(|named| named == id.as_str());
        let mut apps = self
            .apps()
            .filter(|app| named(&app.id) && handles(app, &handled));
        let app = match (apps.next(), apps.next()) {
            (Some(app), None) => &app.id,
            (Some(_), Some(_)) if asker.grant.asks_to_read() => {
                return Ok(Continue(Plan::Find(handled)));
            }
            (Some(_), Some(_)) => return Ok(Break(self.found(&handled))),
            (None, _) => {
                let error = format!("no such app handles `{intent}` with this context");
                return Err(RuntimeError::BadCall(error));
            }
        };
        let (raise, runs) = self.raise(app, &intent, context)?;
        let to = Handler {
            app,
            intent: &intent,
            runs,
        };
        match asker.grant.request(&raise, Some(to)) {
            Asked::Tool(own) if own.name != tool.name => {
                let error = format!(
                    "`{intent}` of `{app}` has a tool of its own: `{}`",
                    own.name
                );
                Err(RuntimeError::BadCall(error))
            }
            _ => Ok(Continue(Plan::ask(asker.grant, raise, Some(to))?)),
        }
    }

    /// Raising `intent` with `context` at `app`: at an instance of it that runs, or else at the app,
    /// which starts it. With whether one runs.
    fn raise(
        &self,
        app: &AppId,
        intent: &str,
        context: Map<String, Value>,
    ) -> Result<(AppRequest, bool), RuntimeError> {
        let given = type_of(&context)?;
        let handler = self.agent().running_handler(app, intent, given).cloned();
        let runs = handler.is_some();
        let request = AppRequest::RaiseIntentRequest {
            meta: self.request_meta(),
            payload: RaiseIntentRequestPayload {
                app: Some(AppIdentifier {
                    app_id: app.to_string(),
                    desktop_agent: None,
                    instance_id: handler.map(|handler| handler.to_string()),
                }),
                context: Context(Value::Object(context)),
                intent: intent.to_owned(),
                metadata: None,
                new_instance: None,
            },
        };
        Ok((request, runs))
    }

    /// The desk's own `tool`, which does `desk`.
    fn plan_desk(
        &self,
        asker: Asker<'_>,
        tool: &Tool,
        desk: DeskTool,
        input: &Value,
    ) -> Result<ControlFlow<Answer, Plan>, RuntimeError> {
        let me = asker.me;
        Ok(Continue(match desk {
            DeskTool::FindApps => Plan::Find(read(input)?),
            DeskTool::ListWindows => {
                let ListWindows {} = read(input)?;
                Plan::Run(Command::ListWindows, json!({}))
            }
            DeskTool::GetContext => {
                let wanted: GetContext = read(input)?;
                Plan::Read(GetCurrentContextRequestPayload {
                    channel_id: self.channel(me, wanted.channel_id)?,
                    context_type: wanted.context_type,
                })
            }
            DeskTool::ShareContext => self.plan_share(asker, read(input)?)?,
            DeskTool::OpenApp => self.plan_open(asker.grant, read(input)?)?,
            DeskTool::ArrangeWindows => plan_arrange(&read(input)?)?,
            DeskTool::SaveWorkspace => {
                let SaveWorkspace { name } = read(input)?;
                Plan::Run(Command::SaveWorkspace, json!({ "name": name }))
            }
            DeskTool::RestoreWorkspace => {
                let RestoreWorkspace { name } = read(input)?;
                Plan::Run(Command::RestoreWorkspace, json!({ "name": name }))
            }
            DeskTool::Notify => {
                let Notify { body, title } = read(input)?;
                let notification = json!({ "title": title, "body": body });
                Plan::Run(
                    Command::CreateNotification,
                    json!({ "notification": notification }),
                )
            }
            DeskTool::RaiseIntent => return self.plan_raise(asker, tool, read(input)?),
        }))
    }

    fn plan_share(&self, asker: Asker<'_>, shared: ShareContext) -> Result<Plan, RuntimeError> {
        type_of(&shared.context)?;
        let channel_id = self.channel(asker.me, shared.channel_id)?;
        if !self.agent().has_channel(&channel_id) {
            let error = format!("no app has opened the channel `{channel_id}`");
            return Err(RuntimeError::BadCall(error));
        }
        let request = AppRequest::BroadcastRequest {
            meta: self.request_meta(),
            payload: BroadcastRequestPayload {
                channel_id,
                context: Context(Value::Object(shared.context)),
                metadata: None,
            },
        };
        Ok(Plan::ask(asker.grant, request, None)?)
    }

    fn plan_open(&self, grant: &Grant, opened: OpenApp) -> Result<Plan, RuntimeError> {
        // An empty one is none, as FDC3 and the tool's schema have it.
        let context = Some(opened.context).filter(|context| !context.is_empty());
        context.as_ref().map(type_of).transpose()?;
        let alone = self.never_joins(&opened.app_id);
        if let Some(app) = alone.filter(|_| context.is_none()) {
            let args = json!({ "appId": app.as_str() });
            return Ok(Plan::Run(Command::LaunchApp, args));
        }
        let request = AppRequest::OpenRequest {
            meta: self.request_meta(),
            payload: OpenRequestPayload {
                app: AppIdentifier {
                    app_id: opened.app_id,
                    desktop_agent: None,
                    instance_id: None,
                },
                context: context.map(|it| Context(Value::Object(it))),
                metadata: None,
            },
        };
        Ok(Plan::ask(grant, request, None)?)
    }

    /// The app that an agent names `app`, if it is a native one that does not speak FDC3. The desktop
    /// agent never hears that such an app has opened, so what opens it is the platform's command.
    fn never_joins(&self, app: &str) -> Option<AppId> {
        let id = self.admitted().directory.named(app)?.clone();
        let AppSource::Native(native) = &self.app(&id).ok()?.source else {
            return None;
        };
        (!native.speaks_fdc3()).then_some(id)
    }

    /// The channel `named`, or the user channel that `me` is on.
    fn channel(&self, me: &InstanceId, named: Option<String>) -> Result<String, RuntimeError> {
        named.or_else(|| self.channel_of(me)).ok_or_else(|| {
            let fix = "the agent is on no user channel: join one, or give a `channelId`";
            RuntimeError::BadCall(fix.to_owned())
        })
    }

    /// The metadata of a request that the runtime makes for an instance.
    pub(super) fn request_meta(&self) -> AppRequestMeta {
        AppRequestMeta {
            request_uuid: RequestUuid(format!("{:032x}", self.ports.ids.next_u128())),
            source: None,
            timestamp: Timestamp(self.ports.clock.now().to_iso8601()),
        }
    }
}

/// `arrange_windows`.
fn plan_arrange(wanted: &ArrangeWindows) -> Result<Plan, RuntimeError> {
    let window = &wanted.instance_id;
    Ok(match wanted.action {
        ArrangeWindowsAction::Move => {
            let position = json!({ "x": need(wanted.x, "x")?, "y": need(wanted.y, "y")? });
            let args = json!({ "instanceId": window, "position": position });
            Plan::Run(Command::MoveWindow, args)
        }
        ArrangeWindowsAction::Resize => {
            let (width, height) = (need(wanted.width, "width")?, need(wanted.height, "height")?);
            let size = json!({ "width": width, "height": height });
            let args = json!({ "instanceId": window, "size": size });
            Plan::Run(Command::ResizeWindow, args)
        }
        ArrangeWindowsAction::Focus => {
            Plan::Run(Command::FocusWindow, json!({ "instanceId": window }))
        }
        ArrangeWindowsAction::Close => {
            Plan::Run(Command::CloseWindow, json!({ "instanceId": window }))
        }
    })
}

/// The type of `context`.
pub(super) fn type_of(context: &Map<String, Value>) -> Result<&str, RuntimeError> {
    let given = context.get("type").and_then(Value::as_str);
    given.ok_or_else(|| RuntimeError::BadCall("`context` needs a `type`, a string".to_owned()))
}
