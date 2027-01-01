//! `call_tool`: an agent uses a tool by its name, whatever program it is in.

use std::ops::ControlFlow::{Break, Continue};

use qordia_agents::{Asked, Permit, Tool};
use qordia_audit::TraceId;
use qordia_core::{json_length, lock};
use qordia_manifest::App;
use qordia_permissions::Command;
use qordia_types::agent_tool_v1::{
    FindApps, FoundApp, FoundApps, OpenWindows, OpenedApp, OpenedAppAppIdentifier, ToolContext,
};
use qordia_types::fdc3::AppRequest;
use qordia_types::manifest_v1::IntentHandler;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::Asker;
use super::at_work::InUse;
use super::planning::Plan;
use crate::error::{RuntimeError, to_platform_error};
use crate::runtime::Runtime;
use crate::runtime::answers::{Answer, Reply};
use crate::runtime::calls::read;

/// The arguments of `call_tool`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ToolCall {
    name: String,
    #[serde(default)]
    input: Map<String, Value>,
    trace_id: Option<String>,
    /// What the agent may cancel it by.
    call_id: Option<String>,
}

impl ToolCall {
    fn trace(&self) -> Result<Option<TraceId>, RuntimeError> {
        let Some(given) = &self.trace_id else {
            return Ok(None);
        };
        let trace = TraceId::parse(given).ok_or_else(|| {
            RuntimeError::BadCall("`traceId` is a UUID or 32 hexadecimal digits".to_owned())
        });
        trace.map(Some)
    }
}

impl Runtime {
    /// `call_tool`, for `asker`.
    pub(super) fn call_tool(&self, asker: Asker<'_>, args: &Value, reply: Reply) {
        let call = read(args).and_then(|call: ToolCall| Ok((call.trace()?, call)));
        let (trace, call) = match call {
            Ok(call) => call,
            Err(error) => return reply(Err(to_platform_error(&error))),
        };
        let ToolCall {
            name,
            input,
            call_id,
            ..
        } = call;
        let Asked::Tool(tool) = asker.grant.call(&name, &input) else {
            return self.deny(asker, Command::CallTool, reply);
        };
        let bytes = json_length(&input);
        let Some((mut used, permit, reply)) = self.admit(asker, tool, bytes, trace, reply) else {
            return;
        };
        used.call = call_id;
        let plan = match self.plan(asker, tool, &Value::Object(input)) {
            Ok(Continue(plan)) => plan.traced(trace),
            Ok(Break(answer)) => return used.recorded(&self.ports, reply)(Ok(answer)),
            Err(error) => {
                let error = to_platform_error(&error);
                return used.recorded(&self.ports, reply)(Err(error));
            }
        };
        match permit {
            Permit::Go => {
                let reply = used.recorded(&self.ports, reply);
                self.carry_out(asker, tool, plan, reply);
            }
            Permit::Ask { lasting } => self.ask_for(asker.grant, used, plan, lasting, reply),
        }
    }

    /// Does what `asker` planned with `tool`, which it may.
    pub(super) fn carry_out(&self, asker: Asker<'_>, tool: &Tool, plan: Plan, reply: Reply) {
        let reply = match plan {
            Plan::Own(..) => reply,
            _ => in_shape(tool, reply),
        };
        match plan {
            Plan::Run(command, args) | Plan::Own(command, args) => {
                self.run_for_agent(asker, command, &args, reply);
            }
            Plan::Find(wanted) => reply(Ok(self.found(&wanted))),
            Plan::Read(payload) => {
                if !self.agent().has_channel(&payload.channel_id) {
                    // The agent declares it, and no app has opened it yet.
                    let (context, metadata) = (None, None);
                    return reply(Ok(Answer::Context(ToolContext { context, metadata })));
                }
                let meta = self.request_meta();
                let request = AppRequest::GetCurrentContextRequest { meta, payload };
                self.ask_agent(asker, tool, &request, reply);
            }
            Plan::Ask(request, _) => self.ask_agent(asker, tool, &request, reply),
        }
    }

    /// Sends the desktop agent `request` from `asker`, for its use of `tool`.
    fn ask_agent(&self, asker: Asker<'_>, tool: &Tool, request: &AppRequest, reply: Reply) {
        let (agent, instance) = (asker.app.id.clone(), asker.me.clone());
        let used = InUse::of(agent, instance, tool, request, true, reply);
        let (uuid, awaits) = (used.request.clone(), used.awaits.clone());
        lock(&self.agents).waiting.push(used);
        if let Err(error) = self.post(asker.me, &json!(request).to_string()) {
            let unanswered = lock(&self.agents).take(asker.me, &uuid, &awaits);
            if let Some(used) = unanswered {
                (used.reply)(Err(to_platform_error(&error)));
            }
        }
    }

    /// `find_apps`: the apps the desk has for its user that take what is `wanted`.
    pub(super) fn found(&self, wanted: &FindApps) -> Answer {
        let running = self.agent().running_apps();
        let found = self.apps().filter(|app| handles(app, wanted));
        let apps = found
            .map(|app| FoundApp {
                app_id: app.id.to_string(),
                title: app.title.clone(),
                description: app.record.description.clone(),
                intents: app.intents.keys().cloned().collect(),
                running: running.contains(app.id.as_str()),
            })
            .collect();
        Answer::Found(FoundApps { apps })
    }
}

/// `reply`, for answers of `tool` in the shape that its schema gives.
fn in_shape(tool: &Tool, reply: Reply) -> Reply {
    let answers = tool.answers();
    Box::new(move |answer| {
        reply(answer.map(|answer| match answer {
            _ if !answers => Answer::Passed,
            Answer::Windows(windows) => Answer::OpenWindows(OpenWindows { windows }),
            Answer::Started(started) => Answer::Opened(OpenedApp {
                app_identifier: OpenedAppAppIdentifier {
                    app_id: started.app_id,
                    instance_id: Some(started.instance_id),
                },
            }),
            answer => answer,
        }));
    })
}

/// Whether `app` takes what is `wanted`: the intent, with the context type if there is one, or the
/// context type alone, with any intent or from a channel. Every app does if nothing is.
pub(super) fn handles(app: &App, wanted: &FindApps) -> bool {
    let context_type = wanted.context_type.as_ref();
    let takes = |handler: &IntentHandler| {
        context_type.is_none_or(|context_type| handler.contexts.contains(context_type))
    };
    match &wanted.intent {
        Some(intent) => app.intents.get(intent).is_some_and(takes),
        None => {
            app.intents.values().any(takes)
                || context_type.is_none_or(|context_type| listens(app, context_type))
        }
    }
}

/// Whether `app` listens for `context_type` on a channel, as its manifest entry says.
fn listens(app: &App, context_type: &String) -> bool {
    app.record.interop.as_ref().is_some_and(|interop| {
        let on_user = interop.user_channels.iter().map(|on| &on.listens_for);
        let on_app = interop.app_channels.iter().map(|on| &on.listens_for);
        on_user
            .chain(on_app)
            .any(|types| types.contains(context_type))
    })
}
