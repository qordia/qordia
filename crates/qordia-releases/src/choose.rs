//! Which kept version of the runtime opens a desk.

use qordia_types::policy_v1::{UpdateChannel, UpdateMode, UpdateRing};
use semver::Version;

use crate::facts::{Facts, Kept, on_channel};

/// What policy says of versions.
#[derive(Clone, Copy, Debug)]
pub struct Rules<F> {
    /// `UpdateMode`, with the launcher's default.
    pub mode: UpdateMode,
    /// `UpdateChannel`.
    pub channel: UpdateChannel,
    /// `UpdateRing`.
    pub ring: UpdateRing,
    /// Why `AllowedRuntimeVersions` refuses a version, if it does.
    pub allowed: F,
}

impl<F: Fn(&Version) -> Result<(), String>> Rules<F> {
    /// Why `version` may not be chosen, if it may not: it is bad, or policy refuses it. No release
    /// carries build metadata, which semver would compare and match, so none is chosen with it.
    fn refusal(&self, version: &Version, facts: &Facts) -> Option<String> {
        if !version.build.is_empty() {
            return Some(format!(
                "Qordia {version} names build metadata, which no release of Qordia does"
            ));
        }
        let below = facts.bad_below.as_ref();
        if facts.bad.contains(version) || below.is_some_and(|lowest| version < lowest) {
            return Some(format!(
                "Qordia {version} was withdrawn, or failed to start on this computer"
            ));
        }
        (self.allowed)(version).err()
    }

    /// Whether `version` may be chosen.
    pub(crate) fn usable(&self, version: &Version, facts: &Facts) -> bool {
        self.refusal(version, facts).is_none()
    }
}

/// Which runtime opens a desk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    /// This version, which is kept.
    Run(Version),
    /// Fetch the version the desk pins, then run it; if that fails, run `otherwise` and warn.
    Fetch {
        /// The version the desk pins.
        pin: Version,
        /// The newest that may run, if one is kept.
        otherwise: Option<Version>,
    },
    /// Run this version instead of the one the desk pins, and warn why.
    Instead {
        /// The newest that may run.
        run: Version,
        /// Why the pin does not.
        why: String,
    },
    /// No kept version may run, for this reason.
    Nothing(String),
}

/// Which kept version opens a desk that pins `pin`, if any: the pin if it may run, fetched first if
/// it is not kept and `UpdateMode` allows; else the newest that may run, with a warning, as a desk
/// is never locked out while a version may run.
#[must_use]
pub fn choose<F>(kept: &[Kept], facts: &Facts, pin: Option<&Version>, rules: &Rules<F>) -> Choice
where
    F: Fn(&Version) -> Result<(), String>,
{
    let newest = newest(kept, facts, rules);
    let Some(pin) = pin else {
        let why = "no version of Qordia that policy allows is installed";
        return newest.map_or_else(|| Choice::Nothing(why.to_owned()), Choice::Run);
    };
    let why = match rules.refusal(pin, facts) {
        Some(why) => why,
        None if kept.iter().any(|kept| kept.version == *pin) => return Choice::Run(pin.clone()),
        None if rules.mode != UpdateMode::Off => {
            let pin = pin.clone();
            return Choice::Fetch {
                pin,
                otherwise: newest,
            };
        }
        None => format!("Qordia {pin} is not installed, and policy fetches no version"),
    };
    match newest {
        Some(run) => Choice::Instead { run, why },
        None => Choice::Nothing(why),
    }
}

/// The newest kept version that may run: on the channel if one is, else of any kind.
#[must_use]
pub fn newest<F>(kept: &[Kept], facts: &Facts, rules: &Rules<F>) -> Option<Version>
where
    F: Fn(&Version) -> Result<(), String>,
{
    newest_on(rules.channel, kept, facts, rules)
}

/// [`newest`], on `channel`.
pub(crate) fn newest_on<F>(
    channel: UpdateChannel,
    kept: &[Kept],
    facts: &Facts,
    rules: &Rules<F>,
) -> Option<Version>
where
    F: Fn(&Version) -> Result<(), String>,
{
    let usable = kept
        .iter()
        .map(|kept| &kept.version)
        .filter(|version| rules.usable(version, facts));
    let on = usable
        .clone()
        .filter(|version| on_channel(channel, version));
    on.max().or_else(|| usable.max()).cloned()
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::tests::{any_version, kept, rules, version, versions};

    #[test]
    fn a_desk_without_a_pin_gets_the_newest_on_its_channel() {
        let all = kept(&["1.0.0", "1.1.0-rc.1", "0.9.0"]);
        let facts = Facts::default();
        let stable = rules(UpdateMode::Self_, UpdateChannel::Stable);
        let run = |v: &str| Choice::Run(version(v));
        assert_eq!(choose(&all, &facts, None, &stable), run("1.0.0"));
        let beta = rules(UpdateMode::Self_, UpdateChannel::Beta);
        assert_eq!(choose(&all, &facts, None, &beta), run("1.1.0-rc.1"));
        let only_rc = kept(&["1.1.0-rc.1"]);
        assert_eq!(choose(&only_rc, &facts, None, &stable), run("1.1.0-rc.1"));
        let nothing = choose(&[], &facts, None, &stable);
        assert!(matches!(nothing, Choice::Nothing(why) if why.contains("installed")));
    }

    #[test]
    fn a_pin_runs_or_is_fetched() {
        let kept = kept(&["1.0.0", "0.9.0"]);
        let facts = Facts::default();
        let own = rules(UpdateMode::Self_, UpdateChannel::Stable);
        let old = version("0.9.0");
        assert_eq!(choose(&kept, &facts, Some(&old), &own), Choice::Run(old));
        let missing = version("0.8.0");
        let fetch = Choice::Fetch {
            pin: missing.clone(),
            otherwise: Some(version("1.0.0")),
        };
        assert_eq!(choose(&kept, &facts, Some(&missing), &own), fetch);
        let managed = rules(UpdateMode::Managed, UpdateChannel::Stable);
        assert_eq!(choose(&kept, &facts, Some(&missing), &managed), fetch);
    }

    #[test]
    fn a_pin_that_cannot_run_gives_the_newest_with_why() {
        let kept = kept(&["1.0.0", "9.0.0"]);
        let mut facts = Facts::default();
        facts.bad.insert(version("0.9.0"));
        let off = rules(UpdateMode::Off, UpdateChannel::Stable);
        for (pin, why) in [
            ("1.0.0+r2", "build metadata"),
            ("0.9.0", "withdrawn"),
            ("9.0.0", "policy allows Qordia <9, and this is 9.0.0"),
            ("0.8.0", "fetches no version"),
        ] {
            let choice = choose(&kept, &facts, Some(&version(pin)), &off);
            let Choice::Instead { run, why: said } = choice else {
                panic!("{pin}: {choice:?}");
            };
            assert_eq!(run, version("1.0.0"));
            assert!(said.contains(why), "{said}");
        }
        let choice = choose(&[], &facts, Some(&version("0.9.0")), &off);
        assert!(matches!(choice, Choice::Nothing(why) if why.contains("withdrawn")));
        facts.bad_below = Some(version("1.0.0"));
        let choice = choose(&kept, &facts, Some(&version("0.9.9")), &off);
        assert!(matches!(choice, Choice::Instead { why, .. } if why.contains("withdrawn")));
    }

    proptest! {
        /// Nothing chosen to run is bad or refused by policy, and a pin that may run and is kept
        /// always runs.
        #[test]
        fn only_a_version_that_may_run_is_chosen(
            kept in versions(),
            bad in prop::collection::vec(any_version(), 0..4),
            pin in prop::option::of(any_version()),
            beta: bool,
        ) {
            let facts = Facts { bad: bad.into_iter().collect(), ..Facts::default() };
            let channel = if beta { UpdateChannel::Beta } else { UpdateChannel::Stable };
            let rules = rules(UpdateMode::Self_, channel);
            let ran = match choose(&kept, &facts, pin.as_ref(), &rules) {
                Choice::Run(run) | Choice::Instead { run, .. } => Some(run),
                Choice::Fetch { otherwise, .. } => otherwise,
                Choice::Nothing(_) => None,
            };
            if let Some(ran) = &ran {
                prop_assert!(rules.usable(ran, &facts));
                prop_assert!(kept.iter().any(|kept| kept.version == *ran));
            }
            let usable = pin.filter(|pin| rules.usable(pin, &facts));
            if let Some(pin) = usable.filter(|pin| kept.iter().any(|kept| kept.version == *pin)) {
                prop_assert_eq!(ran, Some(pin));
            }
        }
    }
}
