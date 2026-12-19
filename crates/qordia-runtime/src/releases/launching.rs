//! Opening a desk from the launcher: the runtime chosen starts, and one that crashes before its
//! desk is up is marked bad if it may be, so that the one before it starts. Then the cleanup.

use core::time::Duration;

use qordia_audit::Exit;
use qordia_core::Timestamp;
use qordia_releases::{Rules, RuntimeStore, StoreError};
use qordia_types::policy_v1::UpdateChannel;
use semver::Version;

use super::{NONE, Releases, Start};
use crate::load::Fetch;
use crate::startup::Installed;

/// How long the launcher waits for a runtime it started at each look, and how many looks: ten
/// minutes in all, as the user may confirm the desk and sign in before it is up.
const LOOK: Duration = Duration::from_secs(1);
const LOOKS: u32 = 600;

/// The `Runs` port: starts the programs of kept runtimes.
pub trait Runs {
    /// A program it started.
    type Started;

    /// Starts the program of `start` with `args`, apart from the launcher, so that it runs on
    /// once the launcher ends.
    ///
    /// # Errors
    ///
    /// Why it could not start, for people.
    fn start(&self, start: &Start, args: &[String]) -> Result<Self::Started, String>;

    /// Waits at most `wait` for `started` to end, and says how it ended, or `None` while it runs.
    fn ended(&self, started: &mut Self::Started, wait: Duration) -> Option<Exit>;

    /// The versions whose programs run on this computer, or `None` if it cannot tell.
    fn running(&self) -> Option<Vec<Version>>;
}

/// How opening a desk from the launcher went, and what to warn of.
#[derive(Debug)]
pub struct Launched {
    /// How it went.
    pub outcome: Outcome,
    /// What to warn of, such as a pin that does not run or a version that crashed.
    pub warnings: Vec<String>,
}

/// How the runtime the launcher started went.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// It runs: its desk is up, or was not yet when the launcher stopped waiting.
    Runs(Version),
    /// It ended so, and not by a crash that marked its version bad: it handed over to the desk
    /// running already, or reported why the desk did not open.
    Ended(Version, Exit),
    /// None started, for this reason.
    Nothing(String),
}

impl<S: RuntimeStore, F: Fetch> Releases<'_, S, F> {
    /// Starts the runtime that [`Self::open`] picks for a desk that pins `pin`, with `args` and
    /// the flag that says the launcher `installed` so started it, and waits until its desk is up or
    /// it ends, as the runtime says when that flag is set. A crash before that marks its version bad if
    /// [`Runtimes::crashed`](super::Runtimes::crashed) says so, and the next one picked starts.
    /// Then it removes what the cleanup names, unless it cannot tell which versions run.
    ///
    /// # Errors
    ///
    /// When the copies or the facts cannot be read.
    pub async fn launch<A, R>(
        &self,
        (pin, args, installed): (Option<&Version>, &[String], Installed),
        rules: &Rules<A>,
        runs: &R,
    ) -> Result<Launched, StoreError>
    where
        A: Fn(&Version) -> Result<(), String>,
        R: Runs,
    {
        let args = [args, &[installed.flag()]].concat();
        let mut warnings = Vec::new();
        let mut outcome = Outcome::Nothing(NONE.to_owned());
        // Each start but the last marks a version bad, of those kept.
        for _ in 0..=self.runtimes.kept()?.len() {
            let opened = self.open(pin, rules).await?;
            let new: Vec<String> = opened
                .warnings
                .into_iter()
                .filter(|warning| !warnings.contains(warning))
                .collect();
            warnings.extend(new);
            let ran = match opened.start {
                Ok(start) => self.run(&start, &args, rules.channel, runs),
                Err(why) => Outcome::Nothing(why),
            };
            if let Outcome::Ended(version, exit) = &ran
                && exit.is_crash()
                && self.runtimes.crashed(version, rules)?
            {
                warnings.push(format!(
                    "Qordia {version} crashed as it started, so it is passed over from now on"
                ));
                continue;
            }
            outcome = ran;
            break;
        }
        self.clean_up(rules, runs, &mut warnings);
        Ok(Launched { outcome, warnings })
    }

    /// Starts the program of `start` with `args`, and waits for it as [`Self::wait`] does.
    fn run<R: Runs>(
        &self,
        start: &Start,
        args: &[String],
        channel: UpdateChannel,
        runs: &R,
    ) -> Outcome {
        let version = start.kept.version.clone();
        let since = self.runtimes.clock.now();
        match runs.start(start, args) {
            Ok(mut started) => match self.wait(runs, &mut started, &version, (channel, since)) {
                Some(exit) => Outcome::Ended(version, exit),
                None => Outcome::Runs(version),
            },
            Err(why) => Outcome::Nothing(format!("Qordia {version} could not start: {why}")),
        }
    }

    /// Waits for `started`, of `version`, until it ends, or its desk is up on `channel` after
    /// `since`, or [`LOOKS`] pass. How it ended, or `None` if it runs.
    fn wait<R: Runs>(
        &self,
        runs: &R,
        started: &mut R::Started,
        version: &Version,
        (channel, since): (UpdateChannel, Timestamp),
    ) -> Option<Exit> {
        for _ in 0..LOOKS {
            if let Some(exit) = runs.ended(started, LOOK) {
                return Some(exit);
            }
            let facts = self.runtimes.facts(channel).ok();
            let up = facts.and_then(|facts| facts.up.get(version).copied());
            if up.is_some_and(|up| up >= since) {
                return None;
            }
        }
        None
    }

    /// Removes the user's copies the cleanup names, adding to `warnings` what it could not.
    fn clean_up<A, R>(&self, rules: &Rules<A>, runs: &R, warnings: &mut Vec<String>)
    where
        A: Fn(&Version) -> Result<(), String>,
        R: Runs,
    {
        let Some(running) = runs.running() else {
            tracing::warn!("no runtime is removed, as the programs that run cannot be read");
            return;
        };
        let removed = match self.runtimes.clean_up(rules, &running) {
            Ok(removed) => removed,
            Err(error) => {
                warnings.push(format!(
                    "The runtimes kept could not be cleaned up: {error}"
                ));
                return;
            }
        };
        for (version, done) in removed {
            match done {
                Ok(()) => tracing::info!(%version, "a runtime no longer needed is removed"),
                Err(error) => {
                    warnings.push(format!("Qordia {version} could not be removed: {error}"));
                }
            }
        }
    }
}
