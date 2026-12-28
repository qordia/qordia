//! Endpoints: the models and MCP servers outside the desk that its agents may call through it, each
//! with how the desk signs in there.

use std::collections::{BTreeMap, BTreeSet};

use qordia_core::{AppId, AppKey, Limit, Scope};
use qordia_types::manifest_v1::{
    self as record, AgentEndpoint, EndpointAuthType, EndpointKind, EndpointModel, KeyHeader,
    ToolRisk,
};
use url::Url;

use crate::auth::{service, within_desk};
use crate::check::{given_name, is_plain, key_path, within};
use crate::error::{Issue, Issues};
use crate::location::is_loopback;
use crate::model::{Manifest, State};
use crate::place::{has_user, inside, is_this_computer};

/// A model or an MCP server outside the desk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Endpoint {
    /// Its id, unique in this manifest and not the key of an app whose intents could be tools.
    pub id: String,
    /// What it is.
    pub kind: EndpointKind,
    /// Where it is: https, or http on a loopback host, with no user, query or fragment.
    pub url: Url,
    /// How the desk signs in there.
    pub auth: EndpointAuth,
    /// What agents ask for at a model's, if the manifest says.
    pub model: Option<EndpointModel>,
    /// The tools of an MCP server that agents may use, by the server's names.
    pub tools: BTreeMap<String, ToolRisk>,
}

/// How the desk signs in to an endpoint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EndpointAuth {
    /// It does not.
    None,
    /// With a key from the keyring, in this header, or as `Authorization: Bearer`.
    Key(Option<KeyHeader>),
    /// With the user's access token for these scopes of the desk's, at least one.
    Broker(BTreeSet<Scope>),
}

impl Endpoint {
    /// Whether requests to `url` are for it. A model's may have a query, where providers put options.
    #[must_use]
    pub fn covers(&self, url: &Url) -> bool {
        match self.kind {
            EndpointKind::Model => {
                let mut bare = url.clone();
                bare.set_query(None);
                inside(&self.url, &bare)
            }
            EndpointKind::Mcp => self.url == *url,
        }
    }
}

impl Manifest {
    /// The models and MCP servers that its agents may call through it, in manifest order. No two cover
    /// one URL.
    #[must_use]
    pub fn endpoints(&self) -> &[Endpoint] {
        &self.endpoints
    }

    /// Leaves the endpoints whose ids `refused` accepts off the desk.
    pub fn leave_out_endpoints(&mut self, refused: impl Fn(&str) -> bool) {
        self.endpoints.retain(|endpoint| !refused(&endpoint.id));
    }

    /// Whether the desk may not reach `endpoint`, whatever policy allows: it is on this computer, and
    /// the desk came from the network. Browsers keep pages from what listens here, and so does the
    /// desk.
    #[must_use]
    pub fn is_kept_from(&self, endpoint: &Endpoint) -> bool {
        let from_here = self.location.scheme() == "file" || is_loopback(&self.location);
        is_this_computer(&endpoint.url) && !from_here
    }
}

/// The name that `tool` of the MCP server `endpoint` has for agents.
#[must_use]
pub fn endpoint_tool(endpoint: &str, tool: &str) -> String {
    format!("{endpoint}__{tool}")
}

/// Whether `name` could be a model's, as providers name them: `meta/llama-4@latest`, `gpt-oss:20b`.
#[must_use]
pub fn is_model_name(name: &str) -> bool {
    is_plain(name, b"-_.:/@+", Limit::ModelNameLength)
}

/// The checked `agents.endpoints` of `manifest`, with their scopes among `desk`, the desk's, and
/// apart from those for the services of `state`. One with a problem is left out.
pub(crate) fn check(
    manifest: &record::PlatformManifest,
    desk: &BTreeSet<Scope>,
    state: &State,
    issues: &mut Issues,
) -> Vec<Endpoint> {
    let listed = manifest.agents.as_ref();
    let listed = listed.map_or(&[][..], |agents| &agents.endpoints);
    let (path, count) = ("agents.endpoints", listed.len());
    let fix = "list fewer endpoints";
    if !within(path, count, Limit::AgentEndpoints, fix, issues) {
        return Vec::new();
    }
    // An agent has no intents, so no tool's name starts with its key.
    let apps = manifest.apps.iter().filter(|app| app.agent.is_none());
    let ids = apps.map(|app| AppId::parse(&app.app_id));
    let keys = ids.flatten().flat_map(|id| AppKey::of(&id));
    let mut taken: BTreeSet<String> = keys.map(|key| key.to_string()).collect();
    let mut endpoints: Vec<Endpoint> = Vec::with_capacity(count);
    for (i, record) in listed.iter().enumerate() {
        let at = |field: &str| format!("{path}[{i}].{field}");
        given_name(&record.id, &at("id"), ("an endpoint", "claude"), issues);
        if !taken.insert(record.id.clone()) {
            let problem = format!("`{}` is an app's or another endpoint's name", record.id);
            let fix = "give it an id of its own, as it names the endpoint's tools";
            issues.push(Issue::new(at("id"), problem, fix));
        }
        let Some(endpoint) = endpoint(record, &at, desk, issues) else {
            continue;
        };
        let overlaps =
            |other: &&Endpoint| other.covers(&endpoint.url) || endpoint.covers(&other.url);
        if let Some(other) = endpoints.iter().find(overlaps) {
            let problem = format!("`{}` covers the same URL", other.id);
            let fix = "make one of the two URLs narrower, or remove one";
            issues.push(Issue::new(at("url"), problem, fix));
        }
        keep_apart(&endpoint, &manifest.apps, state, &at("auth.scopes"), issues);
        endpoints.push(endpoint);
    }
    endpoints
}

fn endpoint(
    record: &AgentEndpoint,
    at: &impl Fn(&str) -> String,
    desk: &BTreeSet<Scope>,
    issues: &mut Issues,
) -> Option<Endpoint> {
    let url = issues.keep(address(&record.url, &at("url")));
    let auth = auth(&record.auth, at, desk, issues);
    if let Some(model) = &record.model {
        check_model(model, record.kind, &at("model"), issues);
    }
    let path = at("tools");
    if record.kind == EndpointKind::Model && !record.tools.is_empty() {
        let problem = "only an MCP server has tools";
        issues.push(Issue::new(&path, problem, "remove it"));
    }
    let fix = "list only the tools that agents use";
    if within(&path, record.tools.len(), Limit::EndpointTools, fix, issues) {
        for name in record.tools.keys().filter(|name| !is_mcp_name(name)) {
            let problem = format!("`{name}` is not the name of an MCP tool");
            let max = Limit::EndpointToolNameLength.max();
            let fix = format!("use at most {max} letters, digits, `_`, `-` and `.`");
            issues.push(Issue::new(key_path(&path, name), problem, fix));
        }
    }
    let tools = record.tools.iter();
    Some(Endpoint {
        id: record.id.clone(),
        kind: record.kind,
        url: url?,
        auth,
        model: record.model.clone(),
        tools: tools
            .map(|(name, tool)| (name.clone(), tool.risk))
            .collect(),
    })
}

/// Checks what an endpoint of `kind` says of its `model`, at `path`.
fn check_model(model: &EndpointModel, kind: EndpointKind, path: &str, issues: &mut Issues) {
    if kind != EndpointKind::Model {
        let problem = "an MCP server has no model";
        issues.push(Issue::new(path, problem, "remove it"));
    }
    if !is_model_name(&model.name) {
        let problem = format!("`{}` is not the name of a model", model.name);
        let max = Limit::ModelNameLength.max();
        let fix = format!(
            "use the provider's name for it, of at most {max} letters, digits and `-_.:/@+`"
        );
        issues.push(Issue::new(format!("{path}.name"), problem, fix));
    }
}

fn address(raw: &str, path: &str) -> Result<Url, Issue> {
    let fix = "use its https URL, such as `https://api.anthropic.com/v1/messages`, or http://localhost for one on this computer";
    let url = service(raw, path, fix)?;
    if has_user(&url) {
        let problem = "it has a user or a password";
        let fix = "remove them, and give the desk a key with `qordia key set`";
        return Err(Issue::new(path, problem, fix));
    }
    Ok(url)
}

fn auth(
    record: &record::EndpointAuth,
    at: &impl Fn(&str) -> String,
    desk: &BTreeSet<Scope>,
    issues: &mut Issues,
) -> EndpointAuth {
    let type_ = record.type_;
    if record.header.is_some() && type_ != EndpointAuthType::Key {
        let problem = "only `key` has a header of its own";
        issues.push(Issue::new(at("auth.header"), problem, "remove it"));
    }
    let path = at("auth.scopes");
    if !record.scopes.is_empty() && type_ != EndpointAuthType::Broker {
        let problem = "only `broker` has scopes";
        issues.push(Issue::new(&path, problem, "remove them"));
    }
    match type_ {
        EndpointAuthType::None => EndpointAuth::None,
        EndpointAuthType::Key => EndpointAuth::Key(record.header),
        EndpointAuthType::Broker => {
            if record.scopes.is_empty() {
                let fix = "list a scope that gives an access token for the endpoint";
                issues.push(Issue::new(&path, "it is empty", fix));
            }
            EndpointAuth::Broker(within_desk(&record.scopes, &path, desk, issues))
        }
    }
}

/// Whether `name` is as MCP has tools named, which fits a header as it is.
fn is_mcp_name(name: &str) -> bool {
    is_plain(name, b"_-.", Limit::EndpointToolNameLength)
}

/// Reports each agent among `apps` that could have a token which `endpoint` takes, as it would then
/// need no gateway, and an endpoint, whose scopes are at `path`, that has one for a service of
/// `state`, which keeps what every app does.
fn keep_apart(
    endpoint: &Endpoint,
    apps: &[record::App],
    state: &State,
    path: &str,
    issues: &mut Issues,
) {
    let EndpointAuth::Broker(scopes) = &endpoint.auth else {
        return;
    };
    let ours = scopes.iter().map(|scope| service_of(scope.as_str()));
    let ours: Vec<String> = ours.collect();
    let takes = |scope: &str| {
        let theirs = service_of(scope);
        let mut ours = ours.iter();
        ours.any(|ours| ours.starts_with(&theirs) || theirs.starts_with(ours))
    };
    for scope in state.remote.iter().flat_map(|service| &service.scopes) {
        if takes(scope.as_str()) {
            let problem = format!("`{scope}` is for the state service");
            let fix = "use the endpoint's own scopes, as no agent may use the state service";
            issues.push(Issue::new(path, problem, fix));
        }
    }
    // More than the caps are reported where they are counted.
    let agents = apps.iter().take(Limit::Apps.max()).enumerate();
    for (i, app) in agents.filter(|(_, app)| app.agent.is_some()) {
        let theirs = app.auth.iter().flat_map(|auth| &auth.scopes);
        let theirs = theirs.take(Limit::Scopes.max());
        for scope in theirs.filter(|scope| takes(scope)) {
            let problem = format!("`{scope}` is for the endpoint `{}`", endpoint.id);
            let fix = "remove it, as an agent calls an endpoint only through the desk";
            issues.push(Issue::new(format!("apps[{i}].auth.scopes"), problem, fix));
        }
    }
}

/// The start of every scope for the service that `scope` is for: its URL, up to the `/` before the
/// scope's own name. That name may have a `/` too, so of two services, one that starts with the
/// other could be the same. A scope that is only a name stands for itself, and tells of no service.
fn service_of(scope: &str) -> String {
    let scope = scope.to_ascii_lowercase();
    let host = scope.find("://").map(|at| at + "://".len());
    let start = host.unwrap_or(0);
    match scope[start..].rfind('/') {
        Some(end) => scope[..=start + end].to_owned(),
        None if host.is_some() => format!("{scope}/"),
        // No scope has a space, so no other starts with this.
        None => format!("{scope} "),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scope_tells_the_service_it_is_for() {
        for (scope, service) in [
            ("api://research/read", "api://research/"),
            ("API://Research/.default", "api://research/"),
            ("api://research/notes/read", "api://research/notes/"),
            ("api://research", "api://research/"),
            ("https://a.example", "https://a.example/"),
            ("notes/read", "notes/"),
            ("notes.read", "notes.read "),
        ] {
            assert_eq!(service_of(scope), service);
        }
    }
}
