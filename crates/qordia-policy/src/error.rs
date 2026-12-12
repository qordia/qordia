//! Why policy stops something: it cannot be read, or one of its settings refuses.

use core::fmt;

use qordia_core::{Classify, ErrorCode};

use crate::settings::Settings;

/// A level that sets policy, highest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// The computer's: `HKLM`, a configuration profile or `/etc/qordia/policy.json`.
    Machine,
    /// The signed-in user's: `HKCU`.
    User,
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Machine => "machine policy",
            Self::User => "user policy",
        })
    }
}

/// What a setting of policy refuses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    /// The level that sets it.
    pub level: Level,
    /// The setting, such as `AllowedManifestUrls`.
    pub key: &'static str,
    /// What it refuses, and why.
    pub problem: String,
    /// What would allow it.
    pub fix: String,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            level,
            key,
            problem,
            fix,
        } = self;
        write!(f, "{level}, {key}: {problem}\n  fix: {fix}")
    }
}

/// Why policy stops something.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PolicyError {
    /// A level's policy is there but cannot be read.
    #[error("the {level} cannot be read: {reason}")]
    Unreadable {
        /// The level.
        level: Level,
        /// Why, for IT.
        reason: String,
    },
    /// A setting refuses.
    #[error("{0}")]
    Refused(Refusal),
}

impl Classify for PolicyError {
    fn code(&self) -> ErrorCode {
        match self {
            Self::Unreadable { .. } => ErrorCode::Unavailable,
            Self::Refused(_) => ErrorCode::PermissionDenied,
        }
    }
}

/// The refusal by the level `settings` of `subject`, from a place it does not allow by itself,
/// and `why` it may not come from there anyway, with the `fix` besides asking IT.
pub(crate) fn place_refusal(
    settings: &Settings,
    subject: &str,
    why: &str,
    fix: &str,
) -> PolicyError {
    let level = settings.level;
    if settings.require_signed {
        let problem = format!("it opens only signed desks, and {subject}: {why}");
        return refuse(level, "RequireSignedManifest", problem, fix);
    }
    let problem = format!("it does not allow {subject}, and {why}");
    let fix = format!("ask IT to allow it, or {fix}");
    refuse(level, "AllowedManifestUrls", problem, &fix)
}

pub(crate) fn refuse(level: Level, key: &'static str, problem: String, fix: &str) -> PolicyError {
    PolicyError::Refused(Refusal {
        level,
        key,
        problem,
        fix: fix.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_names_its_level_and_setting() {
        let refusal = PolicyError::Refused(Refusal {
            level: Level::User,
            key: "AllowedModules",
            problem: "it leaves out acme.audit".to_owned(),
            fix: "add acme.audit".to_owned(),
        });
        let text = refusal.to_string();
        assert_eq!(
            text,
            "user policy, AllowedModules: it leaves out acme.audit\n  fix: add acme.audit"
        );
        assert_eq!(refusal.code(), ErrorCode::PermissionDenied);
        let unreadable = PolicyError::Unreadable {
            level: Level::Machine,
            reason: "access denied".to_owned(),
        };
        assert_eq!(unreadable.code(), ErrorCode::Unavailable);
        assert!(unreadable.to_string().contains("machine policy"));
    }
}
