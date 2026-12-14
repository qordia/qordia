//! How long a desk does without its identity provider, and without the server of its manifest.

use std::time::Duration;

use crate::decide::Policies;
use crate::error::{PolicyError, refuse};

impl Policies {
    /// How long a desk keeps working when it cannot reach its identity provider: the
    /// shortest any level sets, or `None` for no limit.
    #[must_use]
    pub fn offline_grace(&self) -> Option<Duration> {
        let minutes = self.levels.iter().filter_map(|s| s.offline_grace).min()?;
        Some(Duration::from_mins(u64::from(minutes)))
    }

    /// Whether a desk may open from the copy kept of its manifest while its server does not answer.
    /// `age` is how long ago the server gave it, or `None` when nothing tells.
    ///
    /// # Errors
    ///
    /// [`PolicyError::Refused`] by `OfflineGraceMinutes`.
    pub fn check_copy(&self, age: Option<Duration>) -> Result<(), PolicyError> {
        for settings in &self.levels {
            let Some(minutes) = settings.offline_grace else {
                continue;
            };
            let within = Duration::from_mins(u64::from(minutes));
            if age.is_none_or(|age| age >= within) {
                let problem = format!(
                    "it opens a desk without its server only if that answered in the last {minutes} minutes"
                );
                let fix = "open the desk where its server answers, or ask IT for a longer time";
                return Err(refuse(settings.level, "OfflineGraceMinutes", problem, fix));
            }
        }
        Ok(())
    }
}
