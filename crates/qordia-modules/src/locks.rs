//! What machine policy locks: the settings, and the keys of commands, users may not change, by id.

use qordia_core::Limit;

use crate::id::ModuleId;
use crate::settings::is_name;

/// One entry of machine policy's `LockedSettings`: a setting's id, its module's id, a `.` and its
/// name, such as `qordia.dock.position`, a command's id, for its key, or a prefix such as
/// `qordia.dock.*`, which locks every setting and command whose id starts with `qordia.dock.`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lock {
    /// One setting.
    Id(String),
    /// Every setting whose id starts with this and a `.`.
    Under(String),
    /// Every setting, as when what policy locks cannot be read.
    All,
}

impl Lock {
    /// Checks an entry of policy.
    ///
    /// # Errors
    ///
    /// Why `raw` names no setting, for people.
    pub fn parse(raw: &str) -> Result<Self, String> {
        let lock = match raw.strip_suffix(".*") {
            Some(prefix) if ModuleId::parse(prefix).is_ok() || names_setting(prefix) => {
                Self::Under(prefix.to_owned())
            }
            None if names_setting(raw) => Self::Id(raw.to_owned()),
            _ => {
                return Err(format!(
                    "`{raw}` is not the id of a setting or a command, such as qordia.dock.position, or a prefix, such as qordia.dock.*"
                ));
            }
        };
        Ok(lock)
    }

    /// Whether it locks the setting `id`.
    fn locks(&self, id: &str) -> bool {
        match self {
            Self::Id(named) => named == id,
            Self::Under(prefix) => id
                .strip_prefix(prefix.as_str())
                .is_some_and(|rest| rest.starts_with('.')),
            Self::All => true,
        }
    }
}

/// The settings machine policy locks: none, unless it names some.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Locks(Vec<Lock>);

impl Locks {
    /// Each of `locks`, at most [`Limit::PolicyEntries`] from each level of policy.
    #[must_use]
    pub fn new(locks: Vec<Lock>) -> Self {
        debug_assert!(locks.len() <= 2 * Limit::PolicyEntries.max());
        Self(locks)
    }

    /// Whether policy locks the setting `id`.
    #[must_use]
    pub fn locks(&self, id: &str) -> bool {
        self.0.iter().any(|lock| lock.locks(id))
    }
}

/// Whether `id` is a module's id, a `.` and a setting's name, as a setting's id is, or a command's
/// id.
fn names_setting(id: &str) -> bool {
    id.match_indices('.').any(|(at, _)| {
        id.split_at_checked(at).is_some_and(|(module, dotted)| {
            let Ok(module) = ModuleId::parse(module) else {
                return false;
            };
            dotted.strip_prefix('.').is_some_and(is_name) || module.owns(id)
        })
    })
}

/// The id of the setting `name` of the module whose id is `module`, as policy names it.
#[must_use]
pub fn setting_id(module: &str, name: &str) -> String {
    format!("{module}.{name}")
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn an_entry_names_a_setting_or_the_settings_under_a_prefix() {
        let locks = Locks::new(
            ["qordia.desk.themeMode", "qordia.dock.*"]
                .map(|raw| Lock::parse(raw).unwrap())
                .to_vec(),
        );
        assert!(locks.locks("qordia.desk.themeMode"));
        assert!(!locks.locks("qordia.desk.locale"));
        assert!(locks.locks("qordia.dock.position"));
        assert!(locks.locks("qordia.dock.size.large"));
        assert!(!locks.locks("qordia.docker.position"));
        assert!(!locks.locks("qordia.dock"));
        assert!(!Locks::default().locks("qordia.dock.position"));
        assert!(Locks::new(vec![Lock::All]).locks("acme.anything"));
    }

    #[test]
    fn an_entry_that_names_no_setting_is_refused() {
        for bad in [
            "",
            "dock",
            ".dock.x",
            "qordia.dock.**",
            "qordia dock.x",
            "*",
            ".*",
            "qordia..*",
            "acme.",
            "Qordia.desk.themeMode",
            "Qordia.dock.*",
            "acme-.x",
        ] {
            let error = Lock::parse(bad).unwrap_err();
            assert!(
                error.contains("is not the id of a setting"),
                "{bad}: {error}"
            );
        }
        let command = format!("acme.{}", "x".repeat(Limit::SettingNameLength.max() + 1));
        assert_eq!(
            Lock::parse(&command),
            Ok(Lock::Id(command.clone())),
            "a command's"
        );
        let long = format!("acme.{}", "x".repeat(Limit::IdLength.max()));
        assert!(Lock::parse(&long).is_err());
    }

    proptest! {
        #[test]
        fn a_setting_is_locked_by_its_id_or_a_prefix_of_its_module(
            module in "[a-z][a-z0-9]{0,8}(\\.[a-z]([a-z0-9-]{0,7}[a-z0-9])?){0,2}",
            name in "[A-Za-z0-9][A-Za-z0-9._-]{0,12}",
            other in "[A-Za-z0-9][A-Za-z0-9_-]{0,12}",
        ) {
            let id = format!("{module}.{name}");
            let named = Lock::parse(&id).unwrap();
            prop_assert!(named.locks(&id));
            let longer = format!("{id}{other}");
            prop_assert!(!named.locks(&longer));
            let under = Lock::parse(&format!("{module}.*")).unwrap();
            prop_assert!(under.locks(&id));
            let other_module = format!("{module}{other}.{name}");
            prop_assert!(!under.locks(&other_module));
        }
    }
}
