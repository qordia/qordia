//! A fleet in memory, and what every [`Fleet`] does.

use std::collections::BTreeMap;
use std::sync::Mutex;

use qordia_core::{Timestamp, lock};
use qordia_types::fleet_v1::FleetGroup;

use crate::{Fleet, FleetError, Heartbeat, Installation};

/// A fleet that keeps the last of each installation by its desk and id.
#[derive(Debug, Default)]
pub struct MemoryFleet(Mutex<BTreeMap<(String, String), (Timestamp, Heartbeat)>>);

impl Fleet for MemoryFleet {
    fn keep(&self, heard: &[Installation], at: Timestamp) -> Result<(), FleetError> {
        let heard = heard.iter().cloned();
        lock(&self.0).extend(heard.map(|it| ((it.desk, it.id), (at, it.runs))));
        Ok(())
    }

    fn groups(
        &self,
        desk: &str,
        since: Timestamp,
        lately: Timestamp,
    ) -> Result<Vec<FleetGroup>, FleetError> {
        let installations = lock(&self.0);
        let mut groups = BTreeMap::new();
        for ((of, _), (seen, runs)) in installations.iter() {
            if of == desk && *seen >= since {
                let runs = (&runs.version, &runs.webview, &runs.os);
                let (installations, running) = groups.entry(runs).or_insert((0, 0));
                *installations += 1;
                *running += i64::from(*seen >= lately);
            }
        }
        let group = |((version, webview, os), (installations, running))| FleetGroup {
            version: String::clone(version),
            webview: Option::clone(webview),
            os: Option::clone(os),
            installations,
            running,
        };
        Ok(groups.into_iter().map(group).collect())
    }

    fn forget(&self, since: Timestamp) -> Result<(), FleetError> {
        lock(&self.0).retain(|_, (seen, _)| *seen >= since);
        Ok(())
    }
}

/// The heartbeat of a runtime at `version`.
#[must_use]
pub fn heartbeat(version: &str) -> Heartbeat {
    Heartbeat {
        version: version.to_owned(),
        webview: Some("143.0.3650.75".to_owned()),
        os: None,
    }
}

/// Checks that `fleet`, which is empty, does what [`Fleet`] asks.
///
/// # Errors
///
/// When the store fails where it should not.
///
/// # Panics
///
/// When it does not do what the port asks.
pub fn check_fleet(fleet: &dyn Fleet) -> Result<(), FleetError> {
    let installation = |desk: &str, id: u8, version| Installation {
        desk: desk.to_owned(),
        id: format!("{id:032x}"),
        runs: heartbeat(version),
    };
    let [first, second, third] = [1_000, 2_000, 3_000].map(Timestamp::from_millis);
    let of = |desk, version| [1, 2].map(|id| installation(desk, id, version));
    fleet.keep(&of("trading", "0.4.0"), first)?;
    fleet.keep(&of("sales", "0.4.0"), first)?;
    fleet.keep(&[installation("trading", 3, "0.5.0")], second)?;
    // One of them is updated.
    fleet.keep(&[installation("trading", 1, "0.5.0")], third)?;

    let counted = |since, lately| -> Result<Vec<(String, i64, i64)>, FleetError> {
        let groups = fleet.groups("trading", since, lately)?.into_iter();
        let counts = groups.map(|it| (it.version, it.installations, it.running));
        Ok(counts.collect())
    };
    let (old, new) = ("0.4.0".to_owned(), "0.5.0".to_owned());
    let both = [(old, 1, 0), (new.clone(), 2, 1)];
    assert_eq!(counted(first, third)?, both, "all of one desk");
    assert_eq!(counted(second, second)?, [(new, 2, 2)], "those heard since");
    let groups = fleet.groups("trading", first, third)?;
    let heard = heartbeat("0.4.0");
    let runs = groups.first().map(|it| (it.webview.clone(), it.os.clone()));
    assert_eq!(runs, Some((heard.webview, heard.os)), "what they run");

    fleet.forget(second)?;
    assert_eq!(fleet.groups("sales", first, first)?, [], "those forgotten");
    assert_eq!(counted(first, first)?, counted(second, second)?);
    Ok(())
}
