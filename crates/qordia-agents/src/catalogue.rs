//! The tools there are: the desk's own, the intents that its apps mark for agents, and those of the
//! MCP servers that agents may call.

use std::collections::{BTreeMap, BTreeSet};

use qordia_core::{AppId, find_app};
use qordia_manifest::{App, AppSource, Endpoint, Native, endpoint_tool, intent_tool};
use qordia_types::agent_tool_v1::AgentTool;
use qordia_types::manifest_v1::{DeskTool, IntentTool, ToolRisk};
use qordia_types::{fdc3_contexts, tool_shapes};
use serde_json::{Map, Value, json};

/// A tool that agents may use.
#[derive(Clone, Debug)]
pub struct Tool {
    /// Its name, unlike that of any other.
    pub name: String,
    /// What a use of it may do.
    pub risk: ToolRisk,
    /// What it does.
    pub does: Does,
}

/// What a tool does.
#[derive(Clone, Debug)]
pub enum Does {
    /// One of the desk's own.
    Desk(DeskTool),
    /// Raises an intent at a running instance of the app that marks it.
    Intent {
        /// The app.
        app: AppId,
        /// The intent.
        intent: String,
        /// The context types the app takes with it.
        contexts: Vec<String>,
        /// What the app says of it, for a model.
        description: String,
    },
    /// A tool of an MCP server, which agents call through the gateway alone.
    Outside,
}

impl Tool {
    fn desk(tool: DeskTool) -> Self {
        Self {
            name: tool.to_string(),
            risk: risk(tool),
            does: Does::Desk(tool),
        }
    }

    fn intent(app: &App, intent: &str, contexts: &[String], tool: &IntentTool) -> Self {
        Self {
            name: intent_tool(&app.key, intent),
            risk: tool.risk,
            does: Does::Intent {
                app: app.id.clone(),
                intent: intent.to_owned(),
                contexts: contexts.to_vec(),
                description: tool.description.clone(),
            },
        }
    }

    fn outside(endpoint: &str, tool: &str, risk: ToolRisk) -> Self {
        Self {
            name: endpoint_tool(endpoint, tool),
            risk,
            does: Does::Outside,
        }
    }

    /// Whether using it may start the app whose intent it raises. One that only reads never does, as
    /// a new window is a change.
    #[must_use]
    pub fn may_start_its_app(&self) -> bool {
        self.risk != ToolRisk::Read
    }

    /// Whether it raises an intent, whose result may take long.
    #[must_use]
    pub const fn raises(&self) -> bool {
        matches!(
            self.does,
            Does::Intent { .. } | Does::Desk(DeskTool::RaiseIntent)
        )
    }

    /// The tool as a model takes it, for an agent that may read the channels `reads`. `None` for an MCP
    /// server's, which only the server describes.
    pub(crate) fn describe(&self, reads: &BTreeSet<&str>) -> Option<AgentTool> {
        let (description, mut input_schema) = match &self.does {
            Does::Desk(tool) => desk_input(*tool)?,
            Does::Intent {
                contexts,
                description,
                ..
            } => (description.clone(), intent_input(contexts)?),
            Does::Outside => return None,
        };
        if self.reads_context() {
            let properties = input_schema.get_mut("properties")?;
            let channel = properties.get_mut("channelId")?.as_object_mut()?;
            channel.insert("enum".to_owned(), json!(reads));
        }
        Some(AgentTool {
            name: self.name.clone(),
            description,
            risk: self.risk,
            input_schema,
            // Empty for a tool that only does something.
            output_schema: self.answer().map_or_else(|| Some(Map::new()), shape)?,
        })
    }

    /// Whether it is `get_context`.
    pub(crate) const fn reads_context(&self) -> bool {
        matches!(self.does, Does::Desk(DeskTool::GetContext))
    }

    /// Whether it answers something. The others only do something.
    #[must_use]
    pub const fn answers(&self) -> bool {
        self.answer().is_some()
    }

    /// The name of the shape of what it answers, if it answers something.
    const fn answer(&self) -> Option<&'static str> {
        Some(match self.does {
            Does::Desk(DeskTool::FindApps) => "FoundApps",
            Does::Desk(DeskTool::ListWindows) => "OpenWindows",
            Does::Desk(DeskTool::RaiseIntent) => "RaisedIntent",
            Does::Desk(DeskTool::OpenApp) => "OpenedApp",
            Does::Desk(DeskTool::GetContext) | Does::Intent { .. } => "ToolContext",
            Does::Desk(
                DeskTool::ShareContext
                | DeskTool::ArrangeWindows
                | DeskTool::SaveWorkspace
                | DeskTool::RestoreWorkspace
                | DeskTool::Notify,
            )
            | Does::Outside => return None,
        })
    }
}

/// The tools of a desk, its apps and its endpoints.
#[derive(Debug)]
pub struct Catalogue {
    tools: BTreeMap<String, Tool>,
    /// The apps, each with its program if it is a native one.
    apps: Vec<(AppId, Option<Native>)>,
    endpoints: Vec<Endpoint>,
}

impl Catalogue {
    /// The desk's own tools, the intents that `apps` mark, and the tools of `endpoints`.
    #[must_use]
    pub fn new<'a>(
        apps: impl IntoIterator<Item = &'a App, IntoIter: Clone>,
        endpoints: &[Endpoint],
    ) -> Self {
        let apps = apps.into_iter();
        let known = apps.clone().map(|app| {
            let native = match &app.source {
                AppSource::Native(native) => Some(native.clone()),
                _ => None,
            };
            (app.id.clone(), native)
        });
        let desk = DESK.map(Tool::desk);
        let intents = apps.flat_map(|app| {
            let handled = app.intents.iter();
            handled.filter_map(move |(intent, handler)| {
                let tool = handler.agent.as_ref()?;
                Some(Tool::intent(app, intent, &handler.contexts, tool))
            })
        });
        let outside = endpoints.iter().flat_map(|endpoint| {
            let tools = endpoint.tools.iter();
            tools.map(|(name, risk)| Tool::outside(&endpoint.id, name, *risk))
        });
        let tools = desk.into_iter().chain(intents).chain(outside);
        Self {
            apps: known.collect(),
            tools: tools.map(|tool| (tool.name.clone(), tool)).collect(),
            endpoints: endpoints.to_vec(),
        }
    }

    /// The models and MCP servers.
    pub(crate) fn endpoints(&self) -> &[Endpoint] {
        &self.endpoints
    }

    /// The tool `name`.
    pub(crate) fn tool(&self, name: &str) -> Option<&Tool> {
        self.tools.get(name)
    }

    /// The program of the app that a request names `app`, with its directory or without, if that is a
    /// native one.
    pub(crate) fn native(&self, app: &str) -> Option<&Native> {
        let (_, native) = find_app(&self.apps, |(id, _)| id, app)?;
        native.as_ref()
    }

    /// The tool that `intent` of `app` is, if `app` marks it.
    pub(crate) fn intent(&self, app: &AppId, intent: &str) -> Option<&Tool> {
        self.tools.values().find(|tool| {
            matches!(&tool.does, Does::Intent { app: marks, intent: marked, .. }
                if marks == app && marked == intent)
        })
    }
}

/// The desk's own tools.
const DESK: [DeskTool; 10] = [
    DeskTool::FindApps,
    DeskTool::GetContext,
    DeskTool::ListWindows,
    DeskTool::ShareContext,
    DeskTool::RaiseIntent,
    DeskTool::OpenApp,
    DeskTool::ArrangeWindows,
    DeskTool::SaveWorkspace,
    DeskTool::RestoreWorkspace,
    DeskTool::Notify,
];

const fn risk(tool: DeskTool) -> ToolRisk {
    match tool {
        DeskTool::FindApps | DeskTool::GetContext | DeskTool::ListWindows => ToolRisk::Read,
        DeskTool::ShareContext
        | DeskTool::RaiseIntent
        | DeskTool::OpenApp
        | DeskTool::ArrangeWindows
        | DeskTool::SaveWorkspace
        | DeskTool::RestoreWorkspace
        | DeskTool::Notify => ToolRisk::Change,
    }
}

/// The shape `name` of what a tool takes or answers, without the name it gives its type.
fn shape(name: &str) -> Option<Map<String, Value>> {
    let (_, shape) = tool_shapes::SCHEMAS
        .iter()
        .find(|(named, _)| *named == name)?;
    let mut shape: Map<String, Value> = serde_json::from_str(shape).ok()?;
    shape.remove("title");
    Some(shape)
}

/// What `tool` does and the schema of its input.
fn desk_input(tool: DeskTool) -> Option<(String, Map<String, Value>)> {
    let name = match tool {
        DeskTool::FindApps => "FindApps",
        DeskTool::GetContext => "GetContext",
        DeskTool::ListWindows => "ListWindows",
        DeskTool::ShareContext => "ShareContext",
        DeskTool::RaiseIntent => "RaiseIntent",
        DeskTool::OpenApp => "OpenApp",
        DeskTool::ArrangeWindows => "ArrangeWindows",
        DeskTool::SaveWorkspace => "SaveWorkspace",
        DeskTool::RestoreWorkspace => "RestoreWorkspace",
        DeskTool::Notify => "Notify",
    };
    let mut input = shape(name)?;
    let description = input.remove("description")?;
    Some((description.as_str()?.to_owned(), input))
}

/// The schema of the input of an intent that takes `contexts`: one context, of one of those types.
fn intent_input(contexts: &[String]) -> Option<Map<String, Value>> {
    let contexts: Option<Vec<Value>> = contexts.iter().map(|named| context(named)).collect();
    let schema = json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["context"],
        "properties": { "context": { "anyOf": contexts? } },
    });
    serde_json::from_value(schema).ok()
}

/// The schema of a context of `context_type`: FDC3's, or for a type it does not define, any object
/// that says the type.
fn context(context_type: &str) -> Option<Value> {
    let known = fdc3_contexts::SCHEMAS
        .iter()
        .find(|(named, _)| *named == context_type);
    let Some((_, schema)) = known else {
        return Some(json!({
            "type": "object",
            "required": ["type"],
            "properties": { "type": { "const": context_type } },
        }));
    };
    serde_json::from_str(schema).ok()
}
