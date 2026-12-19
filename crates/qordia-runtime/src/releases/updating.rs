//! Updates while a desk runs on a runtime the launcher started (ADR 0021): a check of the channel
//! once one is due, and a record of each update applied or refused.

use core::time::Duration;
use std::thread;

use qordia_audit::{Auditor, Event, Failure};
use qordia_core::Classify;
use qordia_releases::StoreError;
use semver::Version;

use super::Update;

/// When a runtime looks whether an update is due while its desk runs.
struct Cadence {
    /// How long after it starts to look first.
    first: Duration,
    /// How long to wait between looks after.
    every: Duration,
    /// How many looks at most.
    looks: u32,
}

/// A minute after the desk is up, then each hour, for a year at most. A check is due every six
/// hours, as `update_due` says, so a look between reads only the facts.
const WHILE_UP: Cadence = Cadence {
    first: Duration::from_mins(1),
    every: Duration::from_hours(1),
    looks: 24 * 366,
};

/// Looks a minute after it is called, then each hour for a year, whether an update is due, with
/// `check`, and has `audit` record each update applied or refused, for the runtime `running`. It
/// stops once `check` says the runtime never updates itself. It sleeps the thread that calls it.
pub fn keep_updated(
    check: impl FnMut() -> Result<Update, StoreError>,
    running: &Version,
    audit: &Auditor,
) {
    keep_updated_at(&WHILE_UP, check, running, audit);
}

/// What [`keep_updated`] does, at `cadence`.
fn keep_updated_at(
    cadence: &Cadence,
    mut check: impl FnMut() -> Result<Update, StoreError>,
    running: &Version,
    audit: &Auditor,
) {
    let from = running.to_string();
    for look in 0..cadence.looks {
        let wait = if look == 0 {
            cadence.first
        } else {
            cadence.every
        };
        thread::sleep(wait);
        match check() {
            Ok(Update::Never) => return,
            Ok(update) => record(&update, &from, audit),
            Err(error) => tracing::warn!(%error, "cannot check for an update of Qordia"),
        }
    }
}

/// Has `audit` record what `update` did to the runtimes kept, if it applied or refused one, for
/// the runtime `from`.
fn record(update: &Update, from: &str, audit: &Auditor) {
    match update {
        Update::Applied(version) => {
            tracing::info!(%version, "an update of Qordia is kept, which the next start uses");
            let to = version.to_string();
            audit.record(&Event::UpdateApplied { from, to: &to });
        }
        Update::Rejected { version, why } => {
            tracing::warn!(%version, %why, "an update of Qordia is refused");
            let (to, reason) = (version.to_string(), why.to_string());
            let why = Failure {
                code: why.code(),
                reason: &reason,
            };
            audit.record(&Event::UpdateRejected { from, to: &to, why });
        }
        Update::Unreadable(why) => {
            tracing::warn!(%why, "Qordia's channel, or the update it offers, cannot be fetched");
        }
        Update::Never | Update::NotDue | Update::Current => {}
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use qordia_audit::fakes::recorded;
    use qordia_core::fakes::FakeClock;
    use qordia_core::{ErrorCode, Timestamp};
    use qordia_types::audit_event_v1::{AuditType, AuditUpdate};

    use super::*;
    use crate::ReleaseError;

    const QUICK: Cadence = Cadence {
        first: Duration::ZERO,
        every: Duration::ZERO,
        looks: 4,
    };

    fn version(raw: &str) -> Version {
        Version::parse(raw).unwrap()
    }

    #[test]
    fn a_runtime_that_updates_itself_records_each_update_it_applies_or_refuses() {
        let (audit, sink) = recorded(Arc::new(FakeClock::new(Timestamp::EPOCH)));
        let refused = ReleaseError::Refused("its signature is not of its statement".to_owned());
        let mut updates = vec![
            Ok(Update::Applied(version("1.3.0"))),
            Err(StoreError("locked".to_owned())),
            Ok(Update::Rejected {
                version: version("1.4.0"),
                why: refused,
            }),
            Ok(Update::Current),
        ]
        .into_iter();
        let check = || updates.next().unwrap();
        keep_updated_at(&QUICK, check, &version("1.2.0"), &audit);
        let types = [AuditType::UpdateApplied, AuditType::UpdateRejected];
        assert_eq!(sink.types(), types);
        let records = sink.records();
        let to: Vec<_> = records.iter().map(|record| record.update.clone()).collect();
        let update = |to: &str| {
            Some(AuditUpdate {
                from: Some("1.2.0".to_owned()),
                to: Some(to.to_owned()),
            })
        };
        assert_eq!(to, [update("1.3.0"), update("1.4.0")]);
        assert_eq!(records[1].code, Some(ErrorCode::InvalidInput));

        let mut checks = 0;
        let never = || {
            checks += 1;
            Ok(Update::Never)
        };
        keep_updated_at(&QUICK, never, &version("1.2.0"), &audit);
        assert_eq!(
            checks, 1,
            "a runtime that never updates itself stops looking"
        );
    }
}
