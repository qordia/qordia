//! The runtimes kept on this computer: the check of a copy before it starts, what their releases
//! say of other versions, and what needs no network: a crash, a rollback and the cleanup.

use std::collections::BTreeSet;

use qordia_core::Clock;
use qordia_policy::{
    Check, FoundFile, ReleaseRefusal, VerifiedRelease, check_runtime_files, verify_release,
};
use qordia_releases::{
    Fact, Facts, Keeper, Kept, Rules, RuntimeStore, StoreError, crash_marks_bad, highest_kept,
    to_remove, to_roll_back,
};
use qordia_types::policy_v1::UpdateChannel;
use semver::Version;

/// The runtimes kept, and what they are checked against.
pub struct Runtimes<'a, S> {
    /// Keeps the runtimes, and the facts of them.
    pub store: &'a S,
    /// Gives the time each fact is recorded at.
    pub clock: &'a dyn Clock,
    /// The keys that sign releases, as a JSON Web Key Set.
    pub keys: &'a str,
    /// This computer's platform, such as `win32-x64`.
    pub platform: &'a str,
}

/// A version of the user's the cleanup removes, and whether it was removed.
pub type Removal = (Version, Result<(), StoreError>);

/// What the check of a kept copy found.
enum Checked {
    /// It passes, with its release.
    Sound(VerifiedRelease),
    /// It fails, for this reason: a copy of the user's is removed, so that its version may be
    /// fetched again.
    Unsound(String),
    /// It cannot be checked, for this reason, so it is passed over and kept: it cannot be read
    /// now, or is a release this build cannot judge, as a later one may be.
    Unchecked(String),
}

/// A copy to start.
#[derive(Debug, PartialEq, Eq)]
pub struct Start {
    /// The copy.
    pub kept: Kept,
    /// The path of its program in its runtime's folder.
    pub program: String,
}

impl<S: RuntimeStore> Runtimes<'_, S> {
    /// Marks `version`, which crashed before its desk was up, bad if [`crash_marks_bad`] says so
    /// of the copies that pass their check, and says whether it did.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub fn crashed<A>(&self, version: &Version, rules: &Rules<A>) -> Result<bool, StoreError>
    where
        A: Fn(&Version) -> Result<(), String>,
    {
        let (sound, facts) = self.sound(rules.channel)?;
        let bad = crash_marks_bad(version, &sound, &facts, rules);
        if bad {
            self.record(&Fact::Bad(version.clone()))?;
        }
        Ok(bad)
    }

    /// Marks bad the version [`to_roll_back`] names of the copies that pass their check, if any,
    /// and gives it: the newest, which desks without a pin run. A desk's pin is changed in its
    /// manifest.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub fn roll_back<A>(&self, rules: &Rules<A>) -> Result<Option<Version>, StoreError>
    where
        A: Fn(&Version) -> Result<(), String>,
    {
        let (sound, facts) = self.sound(rules.channel)?;
        let rolled = to_roll_back(&sound, &facts, rules);
        if let Some(version) = &rolled {
            self.record(&Fact::Bad(version.clone()))?;
        }
        Ok(rolled)
    }

    /// Removes each of the user's copies [`to_remove`] names of the copies that pass their check,
    /// with `running` the versions that run, and gives each with whether it was removed.
    ///
    /// # Errors
    ///
    /// When the copies or the facts cannot be read.
    pub fn clean_up<A>(
        &self,
        rules: &Rules<A>,
        running: &[Version],
    ) -> Result<Vec<Removal>, StoreError>
    where
        A: Fn(&Version) -> Result<(), String>,
    {
        let (sound, facts) = self.sound(rules.channel)?;
        let removed = to_remove(&sound, &facts, rules, (running, self.clock.now()));
        let remove = |version: Version| {
            let done = self.store.remove(&version);
            (version, done)
        };
        Ok(removed.into_iter().map(remove).collect())
    }

    /// The copies kept, and the facts once each version no release was verified of is checked
    /// and what its release says is recorded: so a version a kept release withdraws is never
    /// chosen, though that release never ran here. A copy of the user's that fails is removed, so
    /// that the version may be fetched again. What cannot be recorded is a warning.
    pub(super) fn survey(
        &self,
        channel: UpdateChannel,
        warnings: &mut Vec<String>,
    ) -> Result<(Vec<Kept>, Facts), StoreError> {
        let (mut kept, facts) = (self.kept()?, self.facts(channel)?);
        let (mut learned, mut removed) = (BTreeSet::new(), BTreeSet::new());
        let unverified = |kept: &&Kept| !facts.verified.contains_key(&kept.version);
        for copy in kept.iter().filter(unverified) {
            if learned.contains(&copy.version) {
                continue;
            }
            match self.check_kept(copy) {
                Checked::Sound(verified) => {
                    let done = self.learn(&copy.version, &verified.withdrawn, Some(&facts));
                    note(warnings, done, &copy.version);
                    learned.insert(copy.version.clone());
                }
                Checked::Unsound(why)
                    if copy.keeper == Keeper::User
                        && self.discard(&copy.version, &why, warnings) =>
                {
                    removed.insert(copy.version.clone());
                }
                _ => {}
            }
        }
        kept.retain(|kept| kept.keeper == Keeper::Installer || !removed.contains(&kept.version));
        let facts = if learned.is_empty() {
            facts
        } else {
            self.facts(channel)?
        };
        Ok((kept, facts))
    }

    /// The first copy of `run` in `kept` that passes its check, an installer's first, as the
    /// cleanup removes the user's. One in the user's folder that fails is removed; one that cannot
    /// be checked is only passed over.
    pub(super) fn checked_copy(
        &self,
        run: &Version,
        kept: &[Kept],
        facts: &Facts,
        warnings: &mut Vec<String>,
    ) -> Option<Start> {
        let mut copies: Vec<&Kept> = kept.iter().filter(|kept| kept.version == *run).collect();
        copies.sort_by_key(|kept| kept.keeper != Keeper::Installer);
        for copy in copies {
            let why = match self.check_kept(copy) {
                Checked::Sound(verified) => {
                    note(
                        warnings,
                        self.learn(run, &verified.withdrawn, Some(facts)),
                        run,
                    );
                    let program = verified.runtime.program;
                    let kept = copy.clone();
                    return Some(Start { kept, program });
                }
                Checked::Unsound(why) => why,
                Checked::Unchecked(why) => {
                    warnings.push(format!("Qordia {run} is passed over, as {why}"));
                    continue;
                }
            };
            if copy.keeper == Keeper::Installer {
                warnings.push(format!(
                    "Qordia {run} is passed over: install it again, as {why}"
                ));
                continue;
            }
            self.discard(run, &why, warnings);
        }
        None
    }

    /// Removes the user's copy of `version`, which fails its check for `why`, and says whether it
    /// did; either way, adds to `warnings` what happened.
    fn discard(&self, version: &Version, why: &str, warnings: &mut Vec<String>) -> bool {
        warnings.push(format!("Qordia {version} is removed, as {why}"));
        let removed = self.store.remove(version);
        if let Err(error) = &removed {
            warnings.push(format!("Qordia {version} could not be removed: {error}"));
        }
        removed.is_ok()
    }

    /// Records `version` verified and each version in `withdrawn` bad, unless `facts` has them.
    pub(super) fn learn(
        &self,
        version: &Version,
        withdrawn: &[Version],
        facts: Option<&Facts>,
    ) -> Result<(), StoreError> {
        if !facts.is_some_and(|facts| facts.verified.contains_key(version)) {
            self.record(&Fact::Verified(version.clone()))?;
        }
        let known = |bad: &&Version| facts.is_some_and(|facts| facts.bad.contains(*bad));
        for bad in withdrawn.iter().filter(|bad| !known(bad)) {
            self.record(&Fact::Bad(bad.clone()))?;
        }
        Ok(())
    }

    /// Records `fact` now.
    pub(super) fn record(&self, fact: &Fact) -> Result<(), StoreError> {
        self.store.record(fact, self.clock.now())
    }

    /// The copies kept, as [`highest_kept`] counts them.
    pub(super) fn kept(&self) -> Result<Vec<Kept>, StoreError> {
        Ok(highest_kept(self.store.kept()?))
    }

    /// The facts recorded, with when `channel` was last checked, as [`Facts::capped`] counts them.
    pub(super) fn facts(&self, channel: UpdateChannel) -> Result<Facts, StoreError> {
        Ok(self.store.facts(channel)?.capped())
    }

    /// The copies that pass their check, and the facts.
    fn sound(&self, channel: UpdateChannel) -> Result<(Vec<Kept>, Facts), StoreError> {
        let (kept, facts) = (self.kept()?, self.facts(channel)?);
        let passes = |kept: &Kept| matches!(self.check_kept(kept), Checked::Sound(_));
        Ok((kept.into_iter().filter(passes).collect(), facts))
    }

    /// The release of the copy `kept`, if its signature holds for its version and this platform
    /// and it holds exactly its runtime's files, each of its size; else why not.
    fn check_kept(&self, kept: &Kept) -> Checked {
        let listing = match self.store.listing(kept) {
            Ok(Ok(listing)) => listing,
            Ok(Err(why)) => return Checked::Unsound(why),
            Err(error) => return Checked::Unchecked(format!("it cannot be read: {error}")),
        };
        let found: Vec<FoundFile> = listing.found.into_iter().map(measured).collect();
        let (statement, signature) = (&listing.statement, &listing.signature);
        let verified = verify_release(
            statement,
            signature,
            self.keys,
            &kept.version,
            self.platform,
        );
        match verified {
            Ok(verified) => match check_runtime_files(&verified.runtime, &found, Check::Start) {
                Ok(()) => Checked::Sound(verified),
                Err(why) => Checked::Unsound(why),
            },
            Err(ReleaseRefusal::Invalid(why)) => Checked::Unsound(why),
            Err(ReleaseRefusal::Unknown(why)) => Checked::Unchecked(why),
        }
    }
}

/// A file found at `path` of `bytes`, not hashed.
pub(super) fn measured((path, bytes): (String, u64)) -> FoundFile {
    FoundFile {
        path,
        bytes,
        sha256: None,
    }
}

/// Adds to `warnings` that what `version`'s release says could not be recorded, if so.
fn note(warnings: &mut Vec<String>, done: Result<(), StoreError>, version: &Version) {
    if let Err(error) = done {
        warnings.push(format!(
            "What Qordia {version}'s release says was not recorded: {error}"
        ));
    }
}
