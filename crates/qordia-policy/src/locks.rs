//! `LockedSettings`: the settings users may not change.

use qordia_core::Limit;
use qordia_modules::{Lock, Locks};
use serde_json::Value;

use crate::decide::Policies;
use crate::settings::{Reader, entry};

const KEY: &str = "LockedSettings";

impl Policies {
    /// The settings users may not change: those any level locks.
    #[must_use]
    pub fn locked_settings(&self) -> Locks {
        let locks = self.levels.iter().flat_map(|level| level.locks.iter());
        Locks::new(locks.cloned().collect())
    }
}

impl Reader<'_> {
    /// What `LockedSettings` locks. A list that cannot be read, or one with an entry that cannot,
    /// locks every setting, the strictest.
    pub(crate) fn locks(&mut self) -> Vec<Lock> {
        let fix =
            "give setting ids, such as qordia.desk.themeMode, or prefixes, such as qordia.dock.*";
        let max = Limit::PolicyEntries.max();
        let items = match self.get(KEY) {
            None => return Vec::new(),
            Some(Value::Array(items)) if items.len() <= max => items,
            Some(_) => {
                let problem = format!(
                    "it is not a list of at most {max} entries, so every setting is locked"
                );
                self.issue(KEY, problem, fix);
                return vec![Lock::All];
            }
        };
        let read = items.iter().enumerate().map(|(i, item)| {
            let lock = entry(item).and_then(|raw| Lock::parse(raw.trim()));
            lock.map_err(|why| (i, why))
        });
        read.collect::<Result<_, _>>().unwrap_or_else(|(i, why)| {
            let problem = format!("{why}, so every setting is locked");
            self.issue(&format!("{KEY}[{i}]"), problem, fix);
            vec![Lock::All]
        })
    }
}
