//! How the runtime starts, whichever desk it opens: for a developer, with `--dev`, only to write
//! its diagnostics, with `--diagnostics <file>`, only to change the key of an endpoint, with
//! `--set-key <endpoint>` or `--remove-key <endpoint>`, only to say which of the desk's native apps can
//! start, with `--check-apps`, or from the launcher, with `--from-launcher`. And the launcher's own
//! `--rollback`.

use std::path::PathBuf;

use qordia_policy::Policies;
use qordia_types::policy_v1::UpdateMode;

use super::{StartupError, flag_value, has_flag};

const DEV_FLAG: &str = "--dev";

const DIAGNOSTICS_FLAG: &str = "--diagnostics";

const CHECK_APPS_FLAG: &str = "--check-apps";

const LAUNCHER_FLAG: &str = "--from-launcher";

const ROLLBACK_FLAG: &str = "--rollback";

const POLICY_FLAG: &str = "--write-policy";

const SET_KEY_FLAG: &str = "--set-key";

const REMOVE_KEY_FLAG: &str = "--remove-key";

/// What to do with the key that the desk signs in to a model or an MCP server with, by the id of the
/// endpoint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyChange {
    /// Keep the one that stdin gives.
    Set(String),
    /// Forget it.
    Remove(String),
}

/// Who the launcher that starts the runtime was installed for (ADR 0021).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Installed {
    /// The user alone.
    User,
    /// Everyone on the computer, as IT installs it.
    Computer,
}

impl Installed {
    /// What the launcher adds to the runtime's arguments: `--from-launcher=user` or
    /// `--from-launcher=computer`.
    #[must_use]
    pub fn flag(self) -> String {
        let scope = match self {
            Self::User => "user",
            Self::Computer => "computer",
        };
        format!("{LAUNCHER_FLAG}={scope}")
    }

    /// `UpdateMode` where policy sets none: `managed` where IT installed Qordia for the whole
    /// computer, as it installs the versions there, and `self` otherwise.
    #[must_use]
    pub const fn unset_update_mode(self) -> UpdateMode {
        match self {
            Self::User => UpdateMode::Self_,
            Self::Computer => UpdateMode::Managed,
        }
    }
}

/// Who the launcher that started the runtime was installed for, if one did, as [`Installed::flag`]
/// in `args` says.
#[must_use]
pub fn from_launcher(args: &[String]) -> Option<Installed> {
    let scope = flag_value(args, LAUNCHER_FLAG, "user or computer").ok()??;
    match scope {
        "user" => Some(Installed::User),
        "computer" => Some(Installed::Computer),
        _ => None,
    }
}

/// Whether `args` ask the launcher to roll back the newest version, so that desks without a pin
/// open on the one before it, instead of opening a desk.
#[must_use]
pub fn rollback_flag(args: &[String]) -> bool {
    has_flag(args, ROLLBACK_FLAG)
}

/// Whether `args` start the desk for a developer: with `--dev` as an argument of its own, which
/// no link can pass, when `policies` allow dev tools.
#[must_use]
pub fn dev_flag(args: &[String], policies: &Policies) -> bool {
    policies.dev(has_flag(args, DEV_FLAG))
}

/// Whether `args` ask only which of the desk's native apps can start on this computer, as `qordia
/// doctor` does.
#[must_use]
pub fn check_apps_flag(args: &[String]) -> bool {
    has_flag(args, CHECK_APPS_FLAG)
}

/// The file that `--diagnostics <file>` in `args` names: the zip of the runtime's diagnostics to
/// write, instead of opening a desk.
///
/// # Errors
///
/// [`StartupError::MissingValue`] when the flag names no file.
pub fn diagnostics_file(args: &[String]) -> Result<Option<PathBuf>, StartupError> {
    let file = flag_value(
        args,
        DIAGNOSTICS_FLAG,
        "the file to write the diagnostics to",
    )?;
    Ok(file.map(PathBuf::from))
}

/// The file that `--write-policy <file>` in `args` names: machine policy for the launcher to write
/// where Group Policy does, as the MSI's `POLICYFILE` asks, instead of opening a desk.
///
/// # Errors
///
/// [`StartupError::MissingValue`] when the flag names no file.
pub fn policy_file(args: &[String]) -> Result<Option<PathBuf>, StartupError> {
    let file = flag_value(args, POLICY_FLAG, "the policy file to write")?;
    Ok(file.map(PathBuf::from))
}

/// The change of a key that `--set-key <endpoint>` or `--remove-key <endpoint>` in `args` asks for,
/// instead of opening the desk.
///
/// # Errors
///
/// [`StartupError::MissingValue`] when the flag names no endpoint.
pub fn key_change(args: &[String]) -> Result<Option<KeyChange>, StartupError> {
    let id = |flag| flag_value(args, flag, "the id of an endpoint");
    if let Some(set) = id(SET_KEY_FLAG)? {
        return Ok(Some(KeyChange::Set(set.to_owned())));
    }
    let remove = id(REMOVE_KEY_FLAG)?;
    Ok(remove.map(|id| KeyChange::Remove(id.to_owned())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup::tests::{args, policies};

    #[test]
    fn diagnostics_are_written_to_the_file_the_flag_names() {
        let file = |list: &[&str]| diagnostics_file(&args(list));
        assert_eq!(file(&["--manifest", "q.json"]), Ok(None));
        let named = PathBuf::from("d.zip");
        assert_eq!(file(&["--diagnostics", "d.zip"]), Ok(Some(named.clone())));
        assert_eq!(file(&["--diagnostics=d.zip", "--dev"]), Ok(Some(named)));
        let missing = file(&["--diagnostics", "--manifest", "q.json"]).unwrap_err();
        assert_eq!(
            missing.to_string(),
            "`--diagnostics` needs the file to write the diagnostics to"
        );
        let policy = PathBuf::from(r"C:\policy.json");
        let written = policy_file(&args(&["--write-policy", r"C:\policy.json"]));
        assert_eq!(written, Ok(Some(policy)));
        assert_eq!(
            policy_file(&args(&["qordia://launch?--write-policy"])),
            Ok(None)
        );
    }

    #[test]
    fn a_key_changes_for_the_endpoint_the_flag_names() {
        let change = |list: &[&str]| key_change(&args(list));
        assert_eq!(change(&["--manifest", "q.json"]), Ok(None));
        let set = KeyChange::Set("claude".to_owned());
        assert_eq!(change(&["--set-key", "claude"]), Ok(Some(set)));
        let remove = KeyChange::Remove("claude".to_owned());
        assert_eq!(change(&["--remove-key=claude"]), Ok(Some(remove)));
        assert!(change(&["--set-key"]).is_err());
        assert_eq!(change(&["qordia://launch?--set-key"]), Ok(None));
    }

    #[test]
    fn the_launcher_says_who_it_was_installed_for() {
        for installed in [Installed::User, Installed::Computer] {
            let flag = installed.flag();
            let args = args(&["--manifest", "q.json", &flag]);
            assert_eq!(from_launcher(&args), Some(installed));
        }
        assert_eq!(from_launcher(&args(&["--manifest", "q.json"])), None);
        assert_eq!(from_launcher(&args(&["--from-launcher=all"])), None);
        assert_eq!(from_launcher(&args(&["--from-launcher"])), None);
        assert_eq!(Installed::Computer.unset_update_mode(), UpdateMode::Managed);
        assert_eq!(Installed::User.unset_update_mode(), UpdateMode::Self_);
        assert!(rollback_flag(&args(&["--rollback"])));
        assert!(!rollback_flag(&args(&["qordia://launch?rollback"])));
    }

    #[test]
    fn only_an_argument_of_its_own_starts_a_desk_for_a_developer() {
        let unmanaged = policies(None);
        let dev = |list: &[&str]| dev_flag(&args(list), &unmanaged);
        assert!(dev(&["--manifest", "qordia.json", "--dev"]));
        assert!(!dev(&["--manifest", "qordia.json"]));
        assert!(!dev(&[
            "qordia://launch?manifest=https://acme.example/q.json&--dev"
        ]));
        assert!(!dev(&["--dev=true"]));
    }

    #[test]
    fn policy_can_turn_dev_tools_off() {
        let off = policies(Some(serde_json::json!({"DevToolsEnabled": false})));
        assert!(!dev_flag(&args(&["--dev"]), &off));
    }
}
