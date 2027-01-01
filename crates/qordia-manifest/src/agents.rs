//! Agents: the apps whose `agent` section lists tools, and the intents that apps mark as tools for
//! them. What an agent may do beyond its tools is a matter for the desk, not the manifest.

use std::collections::{BTreeMap, BTreeSet};

use qordia_core::{AppId, AppKey, Limit};
use qordia_types::manifest_v1::{
    self as record, AppAgent, AppType, DeskTool, EndpointTool, IntentHandler, Permission, ToolRisk,
};

use crate::apps::for_modules_only;
use crate::check::{is_plain, key_path, not_blank, within};
use crate::error::{Issue, Issues};
use crate::intents::handled;

const DESCRIPTION_FIX: &str = "say what the intent does and when to use it, in one line of text";

/// The name of the tool that `intent` of the app with `key` is, for agents.
#[must_use]
pub fn intent_tool(key: &AppKey, intent: &str) -> String {
    format!("{key}__{intent}")
}

/// Whether `name` may name a tool: letters, digits, `_` and `-`, within [`Limit::ToolNameLength`],
/// which the APIs of model providers take.
#[must_use]
pub fn is_tool_name(name: &str) -> bool {
    is_plain(name, b"_-", Limit::ToolNameLength)
}

/// What agents may list beside the desk's own tools.
struct Listable<'a> {
    /// The tools that apps' intents are.
    intents: BTreeSet<String>,
    /// The endpoints by id, each with its tools.
    endpoints: BTreeMap<&'a str, &'a BTreeMap<String, EndpointTool>>,
}

impl<'a> Listable<'a> {
    /// The endpoint whose tool `name` is. No endpoint's id has a `_`.
    fn endpoint_of(&self, name: &'a str) -> Option<&'a str> {
        let (id, tool) = name.split_once("__")?;
        self.endpoints.get(id)?.contains_key(tool).then_some(id)
    }
}

/// Checks the intents that the apps of `manifest` mark for agents, and then the agents among them.
pub(crate) fn check(manifest: &record::PlatformManifest, issues: &mut Issues) {
    let endpoints = manifest.agents.iter().flat_map(|it| &it.endpoints);
    let mut listable = Listable {
        intents: BTreeSet::new(),
        endpoints: endpoints.map(|it| (it.id.as_str(), &it.tools)).collect(),
    };
    // More apps or intents than the caps are reported where they are counted.
    let apps = &manifest.apps;
    let apps = apps.get(..Limit::Apps.max()).unwrap_or(apps);
    for (i, app) in apps.iter().enumerate() {
        // An app whose id has no key is reported at its id.
        let key = AppId::parse(&app.app_id).and_then(|id| AppKey::of(&id));
        let path = format!("apps[{i}].interop.intents.listensFor");
        let intents = handled(app).into_iter().flatten();
        for (intent, handler) in intents.take(Limit::IntentsPerApp.max()) {
            let (Some(tool), Ok(key)) = (&handler.agent, &key) else {
                continue;
            };
            let at = key_path(&path, intent);
            if handler.contexts.is_empty() {
                let problem = "it takes no context, so no agent could use it";
                let fix = "list the context types it takes, such as `fdc3.instrument`";
                issues.push(Issue::new(format!("{at}.contexts"), problem, fix));
            }
            if app.type_ == AppType::Native && tool.risk == ToolRisk::Read {
                let problem = "the user approves whatever an agent asks of a native app, so no intent of it only reads";
                let fix = "mark it `change` or `irreversible`";
                issues.push(Issue::new(format!("{at}.agent.risk"), problem, fix));
            }
            let name = intent_tool(key, intent);
            named(&name, &at, issues);
            described(
                &tool.description,
                &format!("{at}.agent.description"),
                issues,
            );
            listable.intents.insert(name);
        }
    }
    for (i, app) in apps.iter().enumerate() {
        // A native app is none, which is reported at its `agent`.
        if let Some(agent) = app.agent.as_ref().filter(|_| app.type_ != AppType::Native) {
            check_agent(
                app,
                agent,
                &listable,
                &|field| format!("apps[{i}].{field}"),
                issues,
            );
        }
    }
}

/// Reports each intent among `handled`, the intents of a module at `path`, that is marked for
/// agents.
pub fn check_unmarked(handled: &BTreeMap<String, IntentHandler>, path: &str, issues: &mut Issues) {
    for (intent, _) in handled.iter().filter(|(_, it)| it.agent.is_some()) {
        let at = format!("{}.agent", key_path(path, intent));
        let problem = "only an app's intent may be a tool for agents";
        issues.push(Issue::new(at, problem, "remove it"));
    }
}

fn named(name: &str, at: &str, issues: &mut Issues) {
    if !is_tool_name(name) {
        let max = Limit::ToolNameLength.max();
        let problem = format!("its tool would be named `{name}`, which models do not take");
        let fix = format!(
            "name the intent with letters, digits, `_` and `-` only, so that the tool's name has at most {max}"
        );
        issues.push(Issue::new(at, problem, fix));
    }
}

/// Checks a description that a model reads, and that a person should be able to read too.
fn described(text: &str, at: &str, issues: &mut Issues) {
    if !not_blank(text, at.to_owned(), DESCRIPTION_FIX, issues) {
        return;
    }
    if let Some(odd) = text.chars().find(|&c| is_unseen(c)) {
        let problem = format!("it holds U+{:04X}, which people do not see", u32::from(odd));
        let fix = "remove it, and keep the description on one line";
        issues.push(Issue::new(at, problem, fix));
    }
    let limit = Limit::ToolDescriptionChars;
    let fix = format!("shorten it to {} characters or fewer", limit.max());
    within(at, text.chars().count(), limit, &fix, issues);
}

/// Whether `c` shows nothing, so text may hide in it: a control character, one of Unicode's
/// `Default_Ignorable_Code_Point`, or its line and paragraph separators.
#[must_use]
pub const fn is_unseen(c: char) -> bool {
    matches!(
        c,
        '\0'..='\u{1f}'
            | '\u{7f}'..='\u{9f}'
            | '\u{ad}'
            | '\u{34f}'
            | '\u{61c}'
            | '\u{115f}'..='\u{1160}'
            | '\u{17b4}'..='\u{17b5}'
            | '\u{180b}'..='\u{180f}'
            | '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{3164}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}'
            | '\u{ffa0}'
            | '\u{fff0}'..='\u{fff8}'
            | '\u{1bca0}'..='\u{1bca3}'
            | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0000}'..='\u{e0fff}'
    )
}

/// Checks `app`, an `agent`, against what is `listable`.
fn check_agent(
    app: &record::App,
    agent: &AppAgent,
    listable: &Listable<'_>,
    at: &impl Fn(&str) -> String,
    issues: &mut Issues,
) {
    let mut seen = BTreeSet::new();
    for (j, name) in agent.tools.iter().enumerate() {
        let path = at(&format!("agent.tools[{j}]"));
        if !seen.insert(name) {
            let problem = format!("`{name}` is already in this list");
            issues.push(Issue::new(path, problem, "remove it"));
        } else if let Ok(tool) = name.parse::<DeskTool>() {
            let needs = needs(tool).filter(|needs| !app.permissions.contains(needs));
            if let Some(needs) = needs {
                let problem = format!("`{name}` needs the `{needs}` permission");
                let fix = format!("add `{needs}` to the app's `permissions`, or remove the tool");
                issues.push(Issue::new(path, problem, fix));
            }
        } else if let Some(endpoint) = listable.endpoint_of(name) {
            if !agent.endpoints.iter().any(|listed| listed == endpoint) {
                let problem =
                    format!("`{name}` is a tool of `{endpoint}`, which the agent may not call");
                let fix =
                    format!("add `{endpoint}` to the agent's `endpoints`, or remove the tool");
                issues.push(Issue::new(path, problem, fix));
            }
        } else if !listable.intents.contains(name) {
            let problem = format!("the desk has no tool `{name}`");
            let fix = "list a tool of the desk's own, such as `get_context`, `<app>__<intent>` for an intent that its app marks with `agent`, or `<endpoint>__<tool>` for a tool of an MCP server in `agents.endpoints`";
            issues.push(Issue::new(path, problem, fix));
        }
    }
    check_endpoints(&agent.endpoints, listable, at, issues);
    for (j, permission) in app.permissions.iter().enumerate() {
        if not_for_agents(*permission) {
            let problem = format!("no agent may have `{permission}`");
            let path = at(&format!("permissions[{j}]"));
            issues.push(Issue::new(path, problem, "remove it from the agent"));
        }
    }
    // An app of `type` `other` has no session, agent or not.
    if app.type_ == AppType::Web && app.session.is_some() {
        let problem = "an app that shares an agent's session could act for it with no record";
        issues.push(Issue::new(at("session"), problem, "remove it"));
    }
    if handled(app).is_some_and(|handled| !handled.is_empty()) {
        let problem = "an agent handles no intents";
        let path = at("interop.intents.listensFor");
        issues.push(Issue::new(path, problem, "remove them"));
    }
}

/// Checks that each endpoint an agent has `listed` is one of the desk's, and there once.
fn check_endpoints(
    listed: &[String],
    listable: &Listable<'_>,
    at: &impl Fn(&str) -> String,
    issues: &mut Issues,
) {
    let mut seen = BTreeSet::new();
    for (j, id) in listed.iter().enumerate() {
        let path = at(&format!("agent.endpoints[{j}]"));
        if !seen.insert(id) {
            let problem = format!("`{id}` is already in this list");
            issues.push(Issue::new(path, problem, "remove it"));
        } else if !listable.endpoints.contains_key(id.as_str()) {
            let problem = format!("the desk has no endpoint `{id}`");
            let fix = "add it to the desk's `agents.endpoints`, or remove it here";
            issues.push(Issue::new(path, problem, fix));
        }
    }
}

/// The permission `tool` needs, if any.
const fn needs(tool: DeskTool) -> Option<Permission> {
    match tool {
        DeskTool::ListWindows | DeskTool::ArrangeWindows => Some(Permission::WindowsManage),
        DeskTool::OpenApp => Some(Permission::AppsLaunch),
        DeskTool::SaveWorkspace | DeskTool::RestoreWorkspace => Some(Permission::WorkspacesManage),
        DeskTool::FindApps
        | DeskTool::GetContext
        | DeskTool::ShareContext
        | DeskTool::RaiseIntent
        | DeskTool::Notify => None,
    }
}

/// Whether no agent may have `permission`, though other apps may: none of the tools uses it. Those
/// for modules only are reported for every app.
const fn not_for_agents(permission: Permission) -> bool {
    let used = matches!(
        permission,
        Permission::AppsLaunch | Permission::WindowsManage | Permission::WorkspacesManage
    );
    !used && !for_modules_only(permission)
}
