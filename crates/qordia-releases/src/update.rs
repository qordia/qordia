//! When to check for an update and what to fetch, when a version is bad, and when to remove one.

use core::time::Duration;

use qordia_core::Timestamp;
use qordia_types::policy_v1::{UpdateChannel, UpdateMode, UpdateRing};
use semver::Version;

use crate::choose::{Rules, newest, newest_on};
use crate::facts::{Facts, Keeper, Kept, on_channel};

/// How often the runtimes of one user check their channel, together.
pub const CHECK_EVERY: Duration = Duration::from_hours(6);

/// How long a version in the user's folder may go unused before the cleanup removes it.
const UNUSED_FOR: Duration = Duration::from_hours(30 * 24);

/// The file that offers the updates of `channel` in `ring`: `<channel>.json` for pilot, and
/// `<channel>-broad.json` for broad, whose `channel` is still the channel's name.
#[must_use]
pub fn channel_file(channel: UpdateChannel, ring: UpdateRing) -> String {
    match ring {
        UpdateRing::Pilot => format!("{channel}.json"),
        UpdateRing::Broad => format!("{channel}-broad.json"),
    }
}

/// Whether a runtime with `UpdateMode` `mode` checks its channel at all: only with self.
#[must_use]
pub fn checks_for_updates(mode: UpdateMode) -> bool {
    mode == UpdateMode::Self_
}

/// Whether a runtime checks its channel `now`: only as [`checks_for_updates`] says, and unless a
/// runtime of the same user checked within [`CHECK_EVERY`]. A check recorded after `now`, as when
/// the clock was put back, does not hold the next one back.
#[must_use]
pub fn update_due(mode: UpdateMode, facts: &Facts, now: Timestamp) -> bool {
    let recent = |at: Timestamp| at <= now && now < at.saturating_add(CHECK_EVERY);
    checks_for_updates(mode) && !facts.checked.is_some_and(recent)
}

/// Whether to fetch `offered`, the version the channel's file names: only one on the channel that
/// may run, above every version on the channel this user ever verified, so that the file, which is
/// not signed, cannot bring an older release back.
#[must_use]
pub fn wanted_update<F>(offered: &Version, facts: &Facts, rules: &Rules<F>) -> bool
where
    F: Fn(&Version) -> Result<(), String>,
{
    let newer = facts
        .highest_verified(rules.channel)
        .is_none_or(|highest| offered > highest);
    newer && on_channel(rules.channel, offered) && rules.usable(offered, facts)
}

/// Whether `version`, which crashed before its desk was up, is marked bad, so that another starts:
/// only if it was never up here, as a version that ran is not a bad update, and another kept may
/// run, as a desk is never locked out.
#[must_use]
pub fn crash_marks_bad<F>(version: &Version, kept: &[Kept], facts: &Facts, rules: &Rules<F>) -> bool
where
    F: Fn(&Version) -> Result<(), String>,
{
    !facts.up.contains_key(version) && another(version, kept, facts, rules)
}

/// The version a rollback by hand marks bad: the newest that may run, if another kept may run after
/// it.
#[must_use]
pub fn to_roll_back<F>(kept: &[Kept], facts: &Facts, rules: &Rules<F>) -> Option<Version>
where
    F: Fn(&Version) -> Result<(), String>,
{
    let newest = newest(kept, facts, rules)?;
    another(&newest, kept, facts, rules).then_some(newest)
}

/// Whether a kept version other than `version` may run.
fn another<F>(version: &Version, kept: &[Kept], facts: &Facts, rules: &Rules<F>) -> bool
where
    F: Fn(&Version) -> Result<(), String>,
{
    let mut others = kept
        .iter()
        .map(|kept| &kept.version)
        .filter(|kept| *kept != version);
    others.any(|other| rules.usable(other, facts))
}

/// The versions in the user's folder to remove `now`: each that an installer keeps too, and each
/// unused for 30 days or of which nothing is recorded, but never one `running`, nor the newest on
/// either channel that may run, nor the newest of those that were up here, which a change of
/// channel and a rollback need.
#[must_use]
pub fn to_remove<F>(
    kept: &[Kept],
    facts: &Facts,
    rules: &Rules<F>,
    (running, now): (&[Version], Timestamp),
) -> Vec<Version>
where
    F: Fn(&Version) -> Result<(), String>,
{
    let ran: Vec<Kept> = kept
        .iter()
        .filter(|kept| facts.up.contains_key(&kept.version))
        .cloned()
        .collect();
    let channels = [UpdateChannel::Stable, UpdateChannel::Beta];
    let newest = channels.map(|channel| newest_on(channel, kept, facts, rules));
    let known_good = channels.map(|channel| newest_on(channel, &ran, facts, rules));
    let needed = |version: &Version| {
        let mut needed = newest.iter().chain(&known_good).flatten();
        needed.any(|needed| needed == version)
    };
    let installed = |version: &Version| {
        let mut copies = kept.iter().filter(|kept| kept.keeper == Keeper::Installer);
        copies.any(|kept| kept.version == *version)
    };
    let unused = |version: &Version| {
        let used = facts.last_used(version);
        used.is_none_or(|used| used.saturating_add(UNUSED_FOR) <= now)
    };
    let users = kept.iter().filter(|kept| kept.keeper == Keeper::User);
    let removed = users.map(|kept| &kept.version).filter(|version| {
        let spare = installed(version) || (unused(version) && !needed(version));
        spare && !running.contains(version)
    });
    removed.cloned().collect()
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::tests::{at, kept, kept_by, rules, version, versions};

    const HOUR: u64 = 60 * 60 * 1000;
    const DAY: u64 = 24 * HOUR;

    #[test]
    fn each_ring_reads_its_own_file_of_the_channel() {
        let file = |channel, ring| channel_file(channel, ring);
        assert_eq!(
            file(UpdateChannel::Stable, UpdateRing::Pilot),
            "stable.json"
        );
        assert_eq!(
            file(UpdateChannel::Beta, UpdateRing::Broad),
            "beta-broad.json"
        );
    }

    #[test]
    fn the_channel_is_checked_every_six_hours_with_self_only() {
        let mut facts = Facts::default();
        let now = at(100 * DAY);
        assert!(update_due(UpdateMode::Self_, &facts, now));
        assert!(!update_due(UpdateMode::Managed, &facts, now));
        assert!(!update_due(UpdateMode::Off, &facts, now));
        facts.checked = Some(at(100 * DAY - 5 * HOUR));
        assert!(!update_due(UpdateMode::Self_, &facts, now));
        facts.checked = Some(at(100 * DAY - 6 * HOUR));
        assert!(update_due(UpdateMode::Self_, &facts, now));
        facts.checked = Some(at(101 * DAY));
        assert!(update_due(UpdateMode::Self_, &facts, now));
    }

    #[test]
    fn only_a_version_above_all_verified_on_the_channel_that_may_run_is_fetched() {
        let stable = rules(UpdateMode::Self_, UpdateChannel::Stable);
        let beta = rules(UpdateMode::Self_, UpdateChannel::Beta);
        let mut facts = Facts::default();
        assert!(wanted_update(&version("1.0.0"), &facts, &stable));
        facts.verified.insert(version("1.0.0"), at(1));
        for (offered, wanted) in [
            ("1.0.0", false),
            ("0.9.0", false),
            ("1.0.1", true),
            ("1.1.0-rc.1", false),
            ("9.0.0", false),
        ] {
            let got = wanted_update(&version(offered), &facts, &stable);
            assert_eq!(got, wanted, "{offered}");
        }
        assert!(wanted_update(&version("1.1.0-rc.1"), &facts, &beta));
        facts.bad.insert(version("1.0.1"));
        assert!(!wanted_update(&version("1.0.1"), &facts, &stable));
        facts.verified.insert(version("2.0.0-rc.1"), at(2));
        assert!(wanted_update(&version("1.5.0"), &facts, &stable));
        assert!(!wanted_update(&version("1.5.0"), &facts, &beta));
        assert!(!wanted_update(&version("1.5.0+r2"), &facts, &stable));
    }

    #[test]
    fn a_crash_marks_a_version_bad_only_before_it_was_ever_up_and_with_another() {
        let mut facts = Facts::default();
        let one = version("1.1.0");
        let stable = rules(UpdateMode::Self_, UpdateChannel::Stable);
        let alone = kept(&["1.1.0", "9.0.0"]);
        assert!(!crash_marks_bad(&one, &alone, &facts, &stable));
        let both = kept(&["1.0.0", "1.1.0"]);
        assert!(crash_marks_bad(&one, &both, &facts, &stable));
        facts.up.insert(one.clone(), at(1));
        assert!(!crash_marks_bad(&one, &both, &facts, &stable));
    }

    #[test]
    fn a_rollback_marks_the_newest_bad_only_with_another_to_run() {
        let mut facts = Facts::default();
        let stable = rules(UpdateMode::Self_, UpdateChannel::Stable);
        let both = kept(&["1.0.0", "1.1.0", "9.0.0"]);
        let rolled = to_roll_back(&both, &facts, &stable);
        assert_eq!(rolled, Some(version("1.1.0")));
        facts.bad.insert(version("1.0.0"));
        assert_eq!(to_roll_back(&both, &facts, &stable), None);
    }

    fn names(versions: &[Version]) -> Vec<String> {
        versions.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn the_users_spare_versions_are_removed() {
        let kept = kept_by(&[
            ("0.7.0", Keeper::User),
            ("0.8.0", Keeper::User),
            ("0.9.0", Keeper::User),
            ("0.9.1", Keeper::Installer),
            ("0.9.1", Keeper::User),
            ("1.0.0", Keeper::User),
            ("1.1.0-rc.1", Keeper::User),
            ("1.2.0", Keeper::User),
            ("9.0.0", Keeper::User),
        ]);
        let mut facts = Facts::default();
        for copy in &kept[1..] {
            facts.verified.insert(copy.version.clone(), at(DAY));
        }
        facts.up.insert(version("0.8.0"), at(10 * DAY));
        facts.up.insert(version("0.9.0"), at(20 * DAY));
        facts.bad.insert(version("1.2.0"));
        let stable = rules(UpdateMode::Self_, UpdateChannel::Stable);
        let running = [version("0.8.0")];
        let removed = to_remove(&kept, &facts, &stable, (&running, at(45 * DAY)));
        assert_eq!(names(&removed), ["0.7.0", "0.9.1", "1.2.0", "9.0.0"]);
        let later = to_remove(&kept, &facts, &stable, (&[], at(51 * DAY)));
        assert_eq!(names(&later), ["0.7.0", "0.8.0", "0.9.1", "1.2.0", "9.0.0"]);
    }

    proptest! {
        /// The cleanup removes only the user's copies, never one running, and only one an
        /// installer keeps too or one unused for 30 days; what a change of channel or a rollback
        /// would choose stays.
        #[test]
        fn the_cleanup_keeps_what_may_be_needed(
            kept in versions(),
            days in prop::collection::vec(0_u64..60, 8),
            bad: bool,
        ) {
            let now = at(60 * DAY);
            let mut facts = Facts::default();
            for (copy, day) in kept.iter().zip(&days) {
                facts.up.insert(copy.version.clone(), at(day * DAY));
            }
            if bad {
                facts.bad.extend(kept.first().map(|copy| copy.version.clone()));
            }
            let rules = rules(UpdateMode::Self_, UpdateChannel::Stable);
            let running: Vec<Version> = kept.iter().map(|k| k.version.clone()).take(1).collect();
            let removed = to_remove(&kept, &facts, &rules, (&running, now));
            for removed in &removed {
                prop_assert!(!running.contains(removed));
                let copy = |keeper| kept.iter().any(|k| k.version == *removed && k.keeper == keeper);
                prop_assert!(copy(Keeper::User));
                if !copy(Keeper::Installer) {
                    let used = facts.last_used(removed).unwrap();
                    prop_assert!(used.saturating_add(UNUSED_FOR) <= now);
                }
            }
            let left: Vec<Kept> = kept.iter().filter(|k| {
                k.keeper == Keeper::Installer || !removed.contains(&k.version)
            }).cloned().collect();
            for channel in [UpdateChannel::Stable, UpdateChannel::Beta] {
                let newest = |kept: &[Kept]| newest_on(channel, kept, &facts, &rules);
                prop_assert_eq!(newest(&left), newest(&kept));
                let up = |kept: &[Kept]| -> Vec<Kept> {
                    kept.iter().filter(|k| facts.up.contains_key(&k.version)).cloned().collect()
                };
                prop_assert_eq!(newest(&up(&left)), newest(&up(&kept)));
            }
        }
    }
}
