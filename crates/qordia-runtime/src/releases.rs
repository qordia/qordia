//! The runtimes a computer keeps side by side (ADR 0021): which one opens a desk, fetched and
//! verified first if need be, and checked as it starts; the check of a channel for an update, and
//! the checks while a desk runs; a crash, a rollback and the cleanup. `qordia-releases` decides
//! each; this fetches, verifies and keeps.

use std::collections::BTreeSet;

use qordia_policy::Policies;
use qordia_releases::{
    Choice, Fact, Rules, RuntimeStore, StoreError, channel_file, checks_for_updates, choose,
    update_due, wanted_update,
};
use qordia_types::policy_v1::UpdateMode;
use semver::Version;
use url::Url;

use crate::load::Fetch;

mod fetching;
mod launching;
mod runtimes;
mod updating;

pub use fetching::ReleaseError;
pub use launching::{Launched, Outcome, Runs};
pub use runtimes::{Removal, Runtimes, Start};
pub use updating::keep_updated;

/// The runtimes kept, and where releases and the channels' files are.
pub struct Releases<'a, S, F> {
    /// The runtimes kept.
    pub runtimes: Runtimes<'a, S>,
    /// Fetches releases and channels' files.
    pub fetch: &'a F,
    /// Where releases are, each in `v<version>/`.
    pub releases: &'a Url,
    /// Where the channels' files are, each `<channel>.json`.
    pub channels: &'a Url,
}

/// Which runtime opens a desk, and what to warn of.
#[derive(Debug, PartialEq, Eq)]
pub struct Opened {
    /// The copy to start, or why none may.
    pub start: Result<Start, String>,
    /// What to warn of, such as a pin that does not run.
    pub warnings: Vec<String>,
}

/// What a check of the channel for an update did.
#[derive(Debug)]
pub enum Update {
    /// None is ever made: `UpdateMode` is not self.
    Never,
    /// None was due: a runtime of this user checked lately.
    NotDue,
    /// The channel offers nothing to fetch.
    Current,
    /// The channel's file, or the release it offers, could not be fetched or read.
    Unreadable(ReleaseError),
    /// This version was fetched, verified and kept. The next start uses it.
    Applied(Version),
    /// This version was offered and fetched, and refused.
    Rejected {
        /// The version.
        version: Version,
        /// Why.
        why: ReleaseError,
    },
}

/// What machine `policies` says of versions, with `unset` as `UpdateMode` where no level sets it.
#[must_use]
pub fn release_rules(
    policies: &Policies,
    unset: UpdateMode,
) -> Rules<impl Fn(&Version) -> Result<(), String> + '_> {
    Rules {
        mode: policies.update_mode(unset),
        channel: policies.update_channel(),
        ring: policies.update_ring(),
        allowed: |version: &Version| policies.check_runtime(version).map_err(|e| e.to_string()),
    }
}

impl<S: RuntimeStore, F: Fetch> Releases<'_, S, F> {
    /// The runtime that opens a desk that pins `pin`, if any, as [`choose`] picks it: the pin is
    /// fetched first, once, if it is not kept. Each copy is checked before it is chosen. A fetch
    /// may take long, so the caller runs this away from the thread that shows windows.
    ///
    /// # Errors
    ///
    /// When the copies or the facts cannot be read.
    pub async fn open<A>(
        &self,
        pin: Option<&Version>,
        rules: &Rules<A>,
    ) -> Result<Opened, StoreError>
    where
        A: Fn(&Version) -> Result<(), String>,
    {
        let runtimes = &self.runtimes;
        let mut warnings = Vec::new();
        let (mut kept, mut facts) = runtimes.survey(rules.channel, &mut warnings)?;
        let mut passed = BTreeSet::new();
        let mut fetched = false;
        // Each pass returns, fetches the pin once, or passes over a version: the pin at most twice.
        for _ in 0..kept.len().saturating_add(3) {
            kept.retain(|kept| !passed.contains(&kept.version));
            let choice = choose(&kept, &facts, pin, rules);
            let run = match self.step(choice, &mut fetched, &mut warnings).await {
                Step::Run(run) => run,
                Step::Fetched(pin) => {
                    passed.remove(&pin);
                    (kept, facts) = (runtimes.kept()?, runtimes.facts(rules.channel)?);
                    continue;
                }
                Step::Nothing(why) => return Ok(nothing(why, warnings)),
            };
            if let Some(start) = runtimes.checked_copy(&run, &kept, &facts, &mut warnings) {
                return Ok(Opened {
                    start: Ok(start),
                    warnings,
                });
            }
            passed.insert(run);
        }
        Ok(nothing(NONE.to_owned(), warnings))
    }

    /// What [`Self::open`] does on `choice`: runs a version, fetches the pin unless it was
    /// `fetched` already, or gives up. It adds to `warnings` why, once each.
    async fn step(&self, choice: Choice, fetched: &mut bool, warnings: &mut Vec<String>) -> Step {
        let (run, why) = match choice {
            Choice::Instead { run, why } => (run, Some(why)),
            Choice::Fetch { pin, .. } if !*fetched => {
                *fetched = true;
                let failed = self.fetch_release(&pin).await.err();
                warnings
                    .extend(failed.map(|why| format!("Qordia {pin} could not be fetched: {why}")));
                return Step::Fetched(pin);
            }
            Choice::Run(run)
            | Choice::Fetch {
                otherwise: Some(run),
                ..
            } => (run, None),
            Choice::Fetch {
                pin,
                otherwise: None,
            } => {
                let why = format!("Qordia {pin} could not be fetched, and no other is installed");
                return Step::Nothing(why);
            }
            Choice::Nothing(why) => return Step::Nothing(why),
        };
        if let Some(why) = why.filter(|why| !warnings.contains(why)) {
            warnings.push(why);
        }
        Step::Run(run)
    }

    /// Checks the channel `rules` names for an update, if one is due, and fetches it if it is
    /// wanted. Run it away from the thread that shows windows, as [`Self::open`].
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub async fn check_for_update<A>(&self, rules: &Rules<A>) -> Result<Update, StoreError>
    where
        A: Fn(&Version) -> Result<(), String>,
    {
        if !checks_for_updates(rules.mode) {
            return Ok(Update::Never);
        }
        let runtimes = &self.runtimes;
        let facts = runtimes.facts(rules.channel)?;
        if !update_due(rules.mode, &facts, runtimes.clock.now()) {
            return Ok(Update::NotDue);
        }
        runtimes.record(&Fact::Checked(rules.channel))?;
        let mut warnings = Vec::new();
        let (_, facts) = runtimes.survey(rules.channel, &mut warnings)?;
        for warning in warnings {
            tracing::warn!(%warning, "a kept runtime");
        }
        let file = channel_file(rules.channel, rules.ring);
        let offered = match self.offered(rules.channel, &file).await {
            Ok(offered) => offered,
            Err(why) => return Ok(Update::Unreadable(why)),
        };
        if !wanted_update(&offered, &facts, rules) {
            return Ok(Update::Current);
        }
        match self.fetch_release(&offered).await {
            Ok(()) => Ok(Update::Applied(offered)),
            Err(ReleaseError::Store(error)) => Err(error),
            Err(why @ ReleaseError::Load(_)) => Ok(Update::Unreadable(why)),
            Err(why) => Ok(Update::Rejected {
                version: offered,
                why,
            }),
        }
    }
}

/// What a pass of [`Releases::open`] does next.
enum Step {
    /// Checks this version's copies.
    Run(Version),
    /// Lists the copies again, as this pin was fetched.
    Fetched(Version),
    /// Gives up, for this reason.
    Nothing(String),
}

/// Why no runtime opens a desk, when no other reason is known.
const NONE: &str = "no version of Qordia installed passes its check";

fn nothing(why: String, warnings: Vec<String>) -> Opened {
    Opened {
        start: Err(why),
        warnings,
    }
}
