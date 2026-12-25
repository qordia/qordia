//! Agents: whether a desk may have any, which, and what they need approval for.

use qordia_core::AppId;
use url::Url;

pub use qordia_types::policy_v1::AgentApprovals;

use crate::decide::Policies;
use crate::error::{PolicyError, refuse};
use crate::prefix::Prefix;
use crate::reader::Reader;
use crate::settings::URL_FIX;

/// What one level sets of agents.
#[derive(Clone, Debug)]
pub(crate) struct Agents {
    enabled: bool,
    /// `AllowedAgents`.
    allowed: Option<Vec<AppId>>,
    /// `AllowedAgentEndpoints`.
    endpoints: Option<Vec<Prefix>>,
    approvals: Option<AgentApprovals>,
    standing_grants: bool,
}

impl Agents {
    pub(crate) fn read(reader: &mut Reader<'_>) -> Self {
        let app = |raw: &str| AppId::parse(raw).map_err(|error| format!("`{raw}`: {error}"));
        let fix = "give app ids, as desks' manifests have them, such as acme-assistant";
        Self {
            enabled: reader.flag("AgentsEnabled", false),
            allowed: reader.list("AllowedAgents", app, fix),
            endpoints: reader.list("AllowedAgentEndpoints", Prefix::parse, URL_FIX),
            approvals: reader.choice(
                "AgentApprovals",
                (AgentApprovals::Read, "read"),
                "change or read",
            ),
            standing_grants: reader.flag("AgentStandingGrants", false),
        }
    }
}

impl Policies {
    /// Whether the app `id` may be on a desk as an agent.
    ///
    /// # Errors
    ///
    /// [`PolicyError::Refused`] by `AgentsEnabled` or `AllowedAgents`.
    pub fn check_agent(&self, id: &AppId) -> Result<(), PolicyError> {
        for settings in &self.levels {
            let (key, problem) = match &settings.agents {
                Agents { enabled: false, .. } => {
                    ("AgentsEnabled", "it allows no agents".to_owned())
                }
                Agents {
                    allowed: Some(ids), ..
                } if !ids.contains(id) => {
                    ("AllowedAgents", format!("it does not allow the agent {id}"))
                }
                Agents { .. } => continue,
            };
            return Err(refuse(settings.level, key, problem, "ask IT to allow it"));
        }
        Ok(())
    }

    /// Whether a desk's agents may call the model or MCP server at `url` through it.
    ///
    /// # Errors
    ///
    /// [`PolicyError::Refused`] by `AllowedAgentEndpoints`.
    pub fn check_agent_endpoint(&self, url: &Url) -> Result<(), PolicyError> {
        let (key, what) = ("AllowedAgentEndpoints", "agents to call");
        let mut levels = self.levels.iter();
        levels.try_for_each(|s| s.check_url(key, s.agents.endpoints.as_deref(), what, url))
    }

    /// `AgentApprovals`: read if any level says so. Not set: change.
    #[must_use]
    pub fn agent_approvals(&self) -> AgentApprovals {
        let set = self.levels.iter().filter_map(|s| s.agents.approvals);
        set.min().unwrap_or(AgentApprovals::Change)
    }

    /// `AgentStandingGrants`: whether a person may allow an agent the same until they sign out.
    #[must_use]
    pub fn agent_standing_grants(&self) -> bool {
        self.levels.iter().all(|s| s.agents.standing_grants)
    }
}
