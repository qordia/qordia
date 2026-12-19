//! Machine policy from where each system keeps it: the registry on Windows, where Group Policy and
//! Intune write it; managed preferences on macOS, which an MDM profile sets; and
//! `/etc/qordia/policy.json` on Linux. Adapter: implements `qordia_policy::PolicySource`.
#![forbid(unsafe_code)]

mod file;
#[cfg(windows)]
mod registry;

use std::path::{Path, PathBuf};

use qordia_policy::{Level, PolicyError, PolicySource, Read, machine_file};
use serde_json::{Map, Value};

/// Where one level of policy is kept.
#[derive(Debug, PartialEq, Eq)]
pub enum Place {
    /// Qordia's key of the registry, `Software\Policies\Qordia`, in this hive.
    #[cfg(windows)]
    Registry(Hive),
    /// A JSON file in the shape of `schemas/policy.v1.json`.
    Json(PathBuf),
    /// A property list, as macOS keeps managed preferences.
    Plist(PathBuf),
}

/// A hive of the registry.
#[cfg(windows)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hive {
    /// `HKEY_LOCAL_MACHINE`.
    Machine,
    /// `HKEY_CURRENT_USER`.
    User,
}

/// Policy from where it is kept.
#[derive(Debug)]
pub struct StoredPolicy {
    machine: Place,
    user: Option<Place>,
}

impl StoredPolicy {
    /// The machine's policy from `machine`, and the user's from `user`.
    #[must_use]
    pub const fn new(machine: Place, user: Option<Place>) -> Self {
        Self { machine, user }
    }

    /// Policy where this system keeps it.
    fn of_this_system() -> Self {
        #[cfg(windows)]
        {
            let (machine, user) = (Place::Registry(Hive::Machine), Place::Registry(Hive::User));
            Self::new(machine, Some(user))
        }
        #[cfg(target_os = "macos")]
        {
            use qordia_types::policy_settings::PREFERENCE_DOMAIN;
            let file = format!("/Library/Managed Preferences/{PREFERENCE_DOMAIN}.plist");
            Self::new(Place::Plist(PathBuf::from(file)), None)
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            Self::new(Place::Json(PathBuf::from("/etc/qordia/policy.json")), None)
        }
    }

    /// Policy where this system keeps it, which the runtime and the launcher read. In a debug
    /// build, on a computer with no policy at all, `QORDIA_TEST_POLICY` may name a JSON file to
    /// read as the computer's policy instead, for tests. Where IT sets policy, it is ignored, so
    /// that it cannot loosen IT's.
    #[must_use]
    pub fn for_this_computer() -> Self {
        let system = Self::of_this_system();
        #[cfg(debug_assertions)]
        if let Some(file) = std::env::var_os("QORDIA_TEST_POLICY") {
            let unset = Read {
                machine: None,
                user: None,
            };
            if system.read().is_ok_and(|read| read == unset) {
                return Self::new(Place::Json(PathBuf::from(file)), None);
            }
            tracing::warn!("QORDIA_TEST_POLICY is ignored, as this computer has policy");
        }
        system
    }
}

impl PolicySource for StoredPolicy {
    fn read(&self) -> Result<Read, PolicyError> {
        let machine = read(Level::Machine, &self.machine)?;
        let user = match &self.user {
            Some(place) => read(Level::User, place)?,
            None => None,
        };
        Ok(Read { machine, user })
    }
}

/// Writes the machine policy in the JSON file `file` where Group Policy writes it, in place of the
/// policy there, once policy reads it with no issue: the MSI's `POLICYFILE` (ADR 0021). On Windows
/// only, as a configuration profile sets machine policy on macOS.
///
/// # Errors
///
/// When the file cannot be read, policy finds an issue in it, or the registry cannot be written.
pub fn write_machine_policy(file: &Path) -> Result<(), String> {
    let settings = checked(file)?;
    #[cfg(windows)]
    let written = registry::write(
        Hive::Machine,
        qordia_types::policy_settings::REGISTRY_KEY,
        &settings,
    );
    #[cfg(not(windows))]
    let written = {
        drop(settings);
        Err("machine policy is written to the registry, on Windows only".to_owned())
    };
    written
}

/// The settings in the JSON file `file`, named by its full path, if policy reads them with no
/// issue. An installer runs the launcher in a folder of its own, where a relative path means
/// nothing to whoever gave it.
fn checked(file: &Path) -> Result<Map<String, Value>, String> {
    let at = file.display();
    if !file.is_absolute() {
        return Err(format!("{at} is not a full path"));
    }
    let value = file::json(file)?.ok_or_else(|| format!("{at} is not there"))?;
    let (settings, issues) = machine_file(value).map_err(|error| format!("{at}: {error}"))?;
    match issues.first() {
        Some(issue) => Err(format!("{at}: {issue}")),
        None => Ok(settings),
    }
}

fn read(level: Level, place: &Place) -> Result<Option<Value>, PolicyError> {
    let read = match place {
        #[cfg(windows)]
        Place::Registry(hive) => registry::read(*hive, qordia_types::policy_settings::REGISTRY_KEY),
        Place::Json(path) => file::json(path),
        Place::Plist(path) => file::plist(path),
    };
    read.map_err(|reason| PolicyError::Unreadable { level, reason })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn each_level_is_read_from_its_place() {
        let folder = tempfile::tempdir().unwrap();
        let (machine, user) = (
            folder.path().join("machine.json"),
            folder.path().join("user.json"),
        );
        std::fs::write(&machine, r#"{"DevToolsEnabled": false}"#).unwrap();
        let policy = StoredPolicy::new(
            Place::Json(machine.clone()),
            Some(Place::Json(user.clone())),
        );
        let read = policy.read().unwrap();
        assert_eq!(read.machine, Some(json!({ "DevToolsEnabled": false })));
        assert_eq!(read.user, None);
        std::fs::write(&user, "[").unwrap();
        let error = policy.read().unwrap_err();
        assert!(
            matches!(
                error,
                PolicyError::Unreadable {
                    level: Level::User,
                    ..
                }
            ),
            "{error}"
        );
    }

    #[test]
    fn only_a_policy_file_with_no_issue_is_written() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("policy.json");
        assert!(checked(&file).unwrap_err().ends_with("is not there"));
        let relative = checked(Path::new("policy.json")).unwrap_err();
        assert_eq!(relative, "policy.json is not a full path");
        for (bad, why) in [
            (r#"{"NotASetting": 1}"#, "NotASetting"),
            (r#"{"OfflineGraceMinutes": "soon"}"#, "OfflineGraceMinutes"),
            ("[]", "policy.json"),
        ] {
            std::fs::write(&file, bad).unwrap();
            let error = checked(&file).unwrap_err();
            assert!(error.contains(why), "{bad}: {error}");
        }
        std::fs::write(&file, r#"{"DevToolsEnabled": false}"#).unwrap();
        assert_eq!(checked(&file).unwrap()["DevToolsEnabled"], json!(false));
    }

    #[test]
    fn this_system_keeps_policy_where_its_tools_write_it() {
        let place = StoredPolicy::of_this_system().machine;
        #[cfg(windows)]
        assert_eq!(place, Place::Registry(Hive::Machine));
        #[cfg(target_os = "macos")]
        assert_eq!(
            place,
            Place::Plist(PathBuf::from(
                "/Library/Managed Preferences/app.qordia.desktop.plist"
            ))
        );
        #[cfg(not(any(windows, target_os = "macos")))]
        assert_eq!(place, Place::Json(PathBuf::from("/etc/qordia/policy.json")));
    }
}
