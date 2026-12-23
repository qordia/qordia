//! Agents: whether a desk may have any, and which.

use qordia_core::AppId;

use crate::decide::Policies;
use crate::error::{PolicyError, refuse};
use crate::reader::Reader;

/// What one level sets of agents.
#[derive(Clone, Debug)]
pub(crate) struct Agents {
    enabled: bool,
    /// `AllowedAgents`.
    allowed: Option<Vec<AppId>>,
}

impl Agents {
    pub(crate) fn read(reader: &mut Reader<'_>) -> Self {
        let app = |raw: &str| AppId::parse(raw).map_err(|error| format!("`{raw}`: {error}"));
        let fix = "give app ids, as desks' manifests have them, such as acme-assistant";
        Self {
            enabled: reader.flag("AgentsEnabled", false),
            allowed: reader.list("AllowedAgents", app, fix),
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
}
