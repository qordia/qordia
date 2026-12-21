//! The installations that run a company's desks, as their heartbeats tell.

use core::time::Duration;

use qordia_core::{Limit, Timestamp};
use qordia_types::fleet_v1::{FleetGroup, FleetReport};

use crate::attribute::{DESK, INSTALLATION, OS, UPDATE_CHANNEL, UPDATE_RING, VERSION, WEBVIEW};
use crate::metrics::{HEARTBEAT_ROUNDS, Heartbeat, ROUND};

/// How long an installation counts after its last heartbeat.
const KEPT: Duration = Duration::from_hours(30 * 24);

/// The same for one that runs now: two heartbeats.
const RUNNING: Duration = Duration::from_secs(2 * HEARTBEAT_ROUNDS * ROUND.as_secs());

/// An installation that runs a desk, as a heartbeat tells of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installation {
    /// The desk's id.
    pub desk: String,
    /// Its own, which [`is_installation`].
    pub id: String,
    /// What it runs.
    pub runs: Heartbeat,
}

impl Installation {
    /// The installation whose heartbeat has the attributes that `said` gives by key. `None` if it
    /// does not name one: then it cannot be told from others.
    #[must_use]
    pub fn told(said: impl Fn(&str) -> Option<String>) -> Option<Self> {
        let said = |key| {
            let text = said(key)?.replace(char::is_control, " ");
            Some(Limit::IdLength.cut(&text))
        };
        Some(Self {
            desk: said(DESK)?,
            id: said(INSTALLATION).filter(|id| is_installation(id))?,
            runs: Heartbeat {
                version: said(VERSION)?,
                webview: said(WEBVIEW),
                os: said(OS),
                channel: said(UPDATE_CHANNEL),
                ring: said(UPDATE_RING),
            },
        })
    }
}

/// Whether `text` is the id of an installation: 32 digits of lowercase hex.
#[must_use]
pub fn is_installation(text: &str) -> bool {
    let digit = |byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
    text.len() == 32 && text.bytes().all(digit)
}

/// The store of the fleet failed.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the fleet's store: {0}")]
pub struct FleetError(pub String);

/// The `Fleet` port: keeps the last heartbeat of each installation. Its calls block.
pub trait Fleet: Send + Sync {
    /// Keeps what `heard` run, as heard `at`.
    ///
    /// # Errors
    ///
    /// [`FleetError`] when it cannot be kept.
    fn keep(&self, heard: &[Installation], at: Timestamp) -> Result<(), FleetError>;

    /// The installations of `desk` that were heard `since`, by what they run, and how many of them
    /// were heard `lately` too.
    ///
    /// # Errors
    ///
    /// [`FleetError`] when they cannot be read.
    fn groups(
        &self,
        desk: &str,
        since: Timestamp,
        lately: Timestamp,
    ) -> Result<Vec<FleetGroup>, FleetError>;

    /// Forgets the installations that were last heard before `since`.
    ///
    /// # Errors
    ///
    /// [`FleetError`] when they cannot be deleted.
    fn forget(&self, since: Timestamp) -> Result<(), FleetError>;

    /// What the installations of `desk` that count at `now` run.
    ///
    /// # Errors
    ///
    /// As [`Self::groups`].
    fn report(&self, desk: &str, now: Timestamp) -> Result<FleetReport, FleetError> {
        let (since, lately) = (now.saturating_sub(KEPT), now.saturating_sub(RUNNING));
        Ok(FleetReport {
            desk: desk.to_owned(),
            groups: self.groups(desk, since, lately)?,
        })
    }

    /// Forgets the installations that no longer count at `now`.
    ///
    /// # Errors
    ///
    /// As [`Self::forget`].
    fn tidy(&self, now: Timestamp) -> Result<(), FleetError> {
        self.forget(now.saturating_sub(KEPT))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fakes::{MemoryFleet, check_fleet};
    use crate::{Rounds, fakes::heartbeat};

    const ID: &str = "00000000000000000000000000000001";

    /// What a service makes of the first heartbeat of a desk whose installation is `id`.
    fn heard(id: Option<&str>) -> Option<Installation> {
        let mut rounds = Rounds::new("acme-trading", id, heartbeat("0.4.0"), None);
        let beat = rounds.next(Timestamp::from_millis(1_000)).remove(0);
        Installation::told(|key| {
            let found = beat.attributes.iter().find(|it| it.key() == key);
            found.map(|it| it.value().to_owned())
        })
    }

    #[test]
    fn a_heartbeat_tells_of_its_installation() {
        let installation = Installation {
            desk: "acme-trading".to_owned(),
            id: ID.to_owned(),
            runs: heartbeat("0.4.0"),
        };
        assert_eq!(heard(Some(ID)), Some(installation));
        assert_eq!(heard(None), None);
        for odd in ["", "1", "0000000000000000000000000000000A", "<script>"] {
            assert_eq!(heard(Some(odd)), None, "{odd}");
        }
    }

    #[test]
    fn what_a_heartbeat_says_is_cut_and_has_no_control_characters() {
        let long = Limit::IdLength.max() + 1;
        let told = Installation::told(|key| match key {
            INSTALLATION => Some(ID.to_owned()),
            OS => None,
            VERSION => Some("0.4\0.0".to_owned()),
            _ => Some("x".repeat(long)),
        });
        let told = told.unwrap();
        assert_eq!(told.runs.version, "0.4 .0");
        assert_eq!(told.desk.len(), Limit::IdLength.max());
    }

    #[test]
    fn a_fleet_in_memory_is_a_fleet() {
        check_fleet(&MemoryFleet::default()).unwrap();
    }

    #[test]
    fn an_installation_runs_for_two_heartbeats_and_counts_for_thirty_days() {
        let fleet = MemoryFleet::default();
        let heard = heard(Some(ID)).unwrap();
        let at = Timestamp::from_millis(1_000);
        fleet.keep(&[heard], at).unwrap();
        let counts = |after| {
            let now = at.saturating_add(after);
            fleet.tidy(now).unwrap();
            let groups = fleet.report("acme-trading", now).unwrap().groups;
            groups.first().map(|it| (it.installations, it.running))
        };
        let moment = Duration::from_millis(1);
        assert_eq!(counts(Duration::from_mins(30)), Some((1, 1)));
        assert_eq!(counts(Duration::from_mins(30) + moment), Some((1, 0)));
        assert_eq!(counts(KEPT), Some((1, 0)));
        assert_eq!(counts(KEPT + moment), None);
    }
}
