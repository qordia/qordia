//! `call_tool`: an agent uses a tool by its name, whatever program it is in. The desk answers for
//! its apps and windows itself. For a context and an intent it asks the desktop agent in the
//! agent's name, as `window.fdc3` would, so the same rules hold.

use qordia_agents::{Asked, Does, Refusal, Tool};
use qordia_core::{InstanceId, json_length, lock};
use qordia_fdc3::{envelope, response_type};
use qordia_manifest::App;
use qordia_permissions::Command;
use qordia_types::agent_tool_v1::{FindApps, FoundApp, GetContext, ListWindows, ToolContext};
use qordia_types::fdc3::{
    AppIdentifier, AppRequest, AppRequestMeta, Context, GetCurrentContextRequestPayload,
    RaiseIntentRequestPayload, RequestUuid, Timestamp,
};
use qordia_types::manifest_v1::DeskTool;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::Asker;
use super::at_work::InUse;
use crate::error::{RuntimeError, to_platform_error};
use crate::runtime::Runtime;
use crate::runtime::answers::{Answer, Reply};
use crate::runtime::calls::read;

/// The arguments of `call_tool`.
#[derive(Deserialize)]
struct ToolCall {
    name: String,
    #[serde(default)]
    input: Map<String, Value>,
}

/// The input of an intent's tool.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IntentInput {
    context: Map<String, Value>,
}

/// What comes of using a tool.
enum Used {
    Answered(Answer),
    /// The desktop agent answers this request.
    Asks(AppRequest),
}

impl Runtime {
    /// `call_tool`, for `asker`.
    pub(super) fn call_tool(&self, asker: Asker<'_>, args: &Value, reply: Reply) {
        let ToolCall { name, input } = match read(args) {
            Ok(call) => call,
            Err(error) => return reply(Err(to_platform_error(&error))),
        };
        let Asked::Tool(tool) = asker.grant.call(&name, &input) else {
            return self.deny(asker, Command::CallTool, reply);
        };
        let Some(reply) = self.admit(asker, tool, json_length(&input), reply) else {
            return;
        };
        match self.use_tool(asker, tool, &Value::Object(input)) {
            Ok(Used::Answered(answer)) => reply(Ok(answer)),
            Ok(Used::Asks(request)) => self.ask_agent(asker, tool, &request, reply),
            Err(error) => reply(Err(to_platform_error(&error))),
        }
    }

    fn use_tool(&self, asker: Asker<'_>, tool: &Tool, input: &Value) -> Result<Used, RuntimeError> {
        match &tool.does {
            Does::Desk(DeskTool::FindApps) => {
                Ok(Used::Answered(Answer::Found(self.find_apps(&read(input)?))))
            }
            Does::Desk(DeskTool::ListWindows) => {
                let ListWindows {} = read(input)?;
                let windows = self.windows_for(asker.app.into())?;
                Ok(Used::Answered(Answer::Windows(windows)))
            }
            Does::Desk(DeskTool::GetContext) => self.read_channel(asker.me, read(input)?),
            // Each of the desk's other tools changes something, which the grant refuses.
            Does::Desk(_) => Err(RuntimeError::BadCall(Refusal::NeedsApproval.to_string())),
            Does::Intent {
                app,
                intent,
                contexts,
                ..
            } => {
                let IntentInput { context } = read(input)?;
                let given = context
                    .get("type")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if !contexts.iter().any(|takes| takes == given) {
                    let takes = contexts.join("`, `");
                    let error =
                        format!("`context.type` is `{given}`, and the tool takes `{takes}`");
                    return Err(RuntimeError::BadCall(error));
                }
                let handler = self.agent().running_handler(app, intent, given).cloned();
                let handler = handler.ok_or_else(|| RuntimeError::NotRunning(app.clone()))?;
                Ok(Used::Asks(AppRequest::RaiseIntentRequest {
                    meta: self.request_meta(),
                    payload: RaiseIntentRequestPayload {
                        app: Some(AppIdentifier {
                            app_id: app.to_string(),
                            desktop_agent: None,
                            instance_id: Some(handler.to_string()),
                        }),
                        context: Context(Value::Object(context)),
                        intent: intent.clone(),
                        metadata: None,
                        new_instance: None,
                    },
                }))
            }
        }
    }

    /// `get_context`: what the channel that is `wanted`, or the user channel `me` is on, holds.
    fn read_channel(&self, me: &InstanceId, wanted: GetContext) -> Result<Used, RuntimeError> {
        let channel = wanted.channel_id.or_else(|| self.channel_of(me));
        let channel = channel.ok_or_else(|| {
            let fix = "the agent is on no user channel: join one, or give a `channelId`";
            RuntimeError::BadCall(fix.to_owned())
        })?;
        if !self.agent().has_channel(&channel) {
            // The agent declares it, and no app has opened it yet.
            return Ok(Used::Answered(Answer::Context(ToolContext {
                context: None,
                metadata: None,
            })));
        }
        Ok(Used::Asks(AppRequest::GetCurrentContextRequest {
            meta: self.request_meta(),
            payload: GetCurrentContextRequestPayload {
                channel_id: channel,
                context_type: wanted.context_type,
            },
        }))
    }

    /// The metadata of a request that the runtime makes for an instance.
    fn request_meta(&self) -> AppRequestMeta {
        AppRequestMeta {
            request_uuid: RequestUuid(format!("{:032x}", self.ports.ids.next_u128())),
            source: None,
            timestamp: Timestamp(self.ports.clock.now().to_iso8601()),
        }
    }

    /// Sends the desktop agent `request` from `asker`, for its use of `tool`.
    fn ask_agent(&self, asker: Asker<'_>, tool: &Tool, request: &AppRequest, reply: Reply) {
        let (kind, meta) = envelope(request);
        let (uuid, awaits) = (&meta.request_uuid.0, response_type(kind));
        lock(&self.agents).waiting.push(InUse {
            agent: asker.app.id.clone(),
            instance: asker.me.clone(),
            request: uuid.clone(),
            awaits: awaits.clone(),
            tool: tool.name.clone(),
            raises: tool.raises(),
            called: true,
            reply,
        });
        if let Err(error) = self.post(asker.me, &json!(request).to_string()) {
            let unanswered = lock(&self.agents).take(asker.me, uuid, &awaits);
            if let Some(used) = unanswered {
                (used.reply)(Err(to_platform_error(&error)));
            }
        }
    }

    /// `find_apps`: the apps the desk has for its user that handle what is `wanted`.
    fn find_apps(&self, wanted: &FindApps) -> Vec<FoundApp> {
        let running = self.agent().running_apps();
        let found = self.apps().filter(|app| handles(app, wanted));
        found
            .map(|app| FoundApp {
                app_id: app.id.to_string(),
                title: app.title.clone(),
                description: app.record.description.clone(),
                intents: app.intents.keys().cloned().collect(),
                running: running.contains(app.id.as_str()),
            })
            .collect()
    }
}

/// Whether `app` handles an intent that is `wanted`, or nothing is.
fn handles(app: &App, wanted: &FindApps) -> bool {
    let FindApps {
        intent,
        context_type,
    } = wanted;
    if intent.is_none() && context_type.is_none() {
        return true;
    }
    app.intents.iter().any(|(name, handler)| {
        let takes = |wanted| handler.contexts.contains(wanted);
        intent.as_ref().is_none_or(|wanted| wanted == name)
            && context_type.as_ref().is_none_or(takes)
    })
}
