//! The tools there are: the desk's own, and the intents that its apps mark for agents.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use qordia_core::AppId;
use qordia_manifest::{App, intent_tool};
use qordia_types::agent_tool_v1::AgentTool;
use qordia_types::fdc3_contexts;
use qordia_types::manifest_v1::{DeskTool, IntentTool, ToolRisk};
use serde_json::{Map, Value, json};

/// The schema whose definitions describe the input of the desk's own tools.
static INPUTS: LazyLock<Value> = LazyLock::new(|| {
    let schema = include_str!("../../../schemas/ipc/qordia/agent-tool.v1.json");
    serde_json::from_str(schema).unwrap_or_default()
});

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

    /// The tool as a model takes it. `None` where the schemas have none, which tests rule out.
    pub(crate) fn describe(&self) -> Option<AgentTool> {
        let (description, input_schema) = match &self.does {
            Does::Desk(tool) => desk_input(*tool)?,
            Does::Intent {
                contexts,
                description,
                ..
            } => (description.clone(), intent_input(contexts)?),
        };
        Some(AgentTool {
            name: self.name.clone(),
            description,
            risk: self.risk,
            input_schema,
        })
    }
}

/// The tools of a desk.
#[derive(Debug)]
pub struct Catalogue(BTreeMap<String, Tool>);

impl Catalogue {
    /// The desk's own tools, and the intents that `apps` mark.
    #[must_use]
    pub fn new<'a>(apps: impl IntoIterator<Item = &'a App>) -> Self {
        let desk = DESK.map(Tool::desk);
        let intents = apps.into_iter().flat_map(|app| {
            let handled = app.intents.iter();
            handled.filter_map(move |(intent, handler)| {
                let tool = handler.agent.as_ref()?;
                Some(Tool::intent(app, intent, &handler.contexts, tool))
            })
        });
        let tools = desk.into_iter().chain(intents);
        Self(tools.map(|tool| (tool.name.clone(), tool)).collect())
    }

    /// The tool `name`.
    pub(crate) fn tool(&self, name: &str) -> Option<&Tool> {
        self.0.get(name)
    }

    /// The tool that `intent` of `app` is, if `app` marks it.
    pub(crate) fn intent(&self, app: &AppId, intent: &str) -> Option<&Tool> {
        self.0.values().find(|tool| {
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

/// What `tool` does and the schema of its input, from [`INPUTS`].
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
    let input = INPUTS.pointer(&format!("/definitions/{name}"))?;
    let mut input = input.as_object()?.clone();
    input.remove("title");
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
