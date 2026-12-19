//! The facts recorded of the runtimes, in a folder `facts`: one file each, in the folder of its
//! kind, named by its version or channel, holding when it was last recorded in milliseconds. Its
//! name is the fact, so one whose time cannot be read still counts.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::time::UNIX_EPOCH;

use qordia_core::{Limit, Timestamp};
use qordia_releases::{Fact, Facts, StoreError};
use qordia_runtime::read_file;
use qordia_types::policy_v1::UpdateChannel;
use semver::Version;

use crate::{entries, failed, remove_quietly, unique, version_of};

const VERIFIED: &str = "verified";
const BAD: &str = "bad";
const UP: &str = "up";
const CHECKED: &str = "checked";

/// What a fact is written into, in `facts`, before its name.
const RECORDING: &str = ".recording-";

/// Most bytes of a fact's time: the digits of the largest number of milliseconds.
const TIME_BYTES: usize = 20;

/// The facts in `facts`, with when `channel` was last checked.
pub(crate) fn read(facts: &Path, channel: UpdateChannel) -> Result<Facts, StoreError> {
    let bad = entries(&facts.join(BAD))?;
    Ok(Facts {
        verified: times(&facts.join(VERIFIED))?,
        up: times(&facts.join(UP))?,
        bad: bad.iter().filter_map(version_of).collect(),
        bad_below: None,
        checked: time(&facts.join(CHECKED).join(channel.to_string())),
    })
}

/// When each fact in `folder` was last recorded, by its version.
fn times(folder: &Path) -> Result<BTreeMap<Version, Timestamp>, StoreError> {
    let fact = |entry: fs::DirEntry| {
        let version = version_of(&entry)?;
        Some((version, time(&entry.path()).unwrap_or(Timestamp::EPOCH)))
    };
    Ok(entries(folder)?.into_iter().filter_map(fact).collect())
}

/// When the fact at `path` was last recorded, if it was: the time it holds or, if that cannot be
/// read, when its file was written.
fn time(path: &Path) -> Option<Timestamp> {
    let held = read_file(path, TIME_BYTES)
        .ok()
        .and_then(|text| std::str::from_utf8(&text).ok()?.parse().ok());
    let millis = held.or_else(|| {
        let written = fs::metadata(path).ok()?.modified().ok()?;
        u64::try_from(written.duration_since(UNIX_EPOCH).ok()?.as_millis()).ok()
    })?;
    Some(Timestamp::from_millis(millis))
}

/// Records `fact` at `at` in `facts`: written beside, then moved over the fact recorded before.
/// Then it forgets all but the facts of the kind [`Facts::capped`] counts, and one more.
pub(crate) fn record(facts: &Path, fact: &Fact, at: Timestamp) -> Result<(), StoreError> {
    let (kind, name) = match fact {
        Fact::Verified(version) => (VERIFIED, version.to_string()),
        Fact::Bad(version) => (BAD, version.to_string()),
        Fact::Up(version) => (UP, version.to_string()),
        Fact::Checked(channel) => (CHECKED, channel.to_string()),
    };
    let folder = facts.join(kind);
    fs::create_dir_all(&folder).map_err(|error| failed(&folder, &error))?;
    // Beside the folder of its kind, so that one left as its process ended is never counted.
    let (writing, path) = (facts.join(unique(RECORDING)), folder.join(name));
    let recorded = write_through(&writing, at).and_then(|()| fs::rename(&writing, &path));
    if let Err(error) = recorded {
        remove_quietly(&writing);
        return Err(failed(&path, &error));
    }
    if kind != CHECKED {
        forget_lowest(&folder);
    }
    Ok(())
}

/// Writes `at` into the new file `path`, and onto the disk before the file is moved: so a fact
/// recorded as its computer stops is whole or not there.
fn write_through(path: &Path, at: Timestamp) -> std::io::Result<()> {
    let mut file = fs::File::create(path)?;
    file.write_all(at.as_millis().to_string().as_bytes())?;
    file.sync_all()
}

/// Forgets the facts in `folder` below the highest [`Limit::RuntimeVersions`] and one more: past
/// that many marked bad, the lowest of them has every version below count as bad.
fn forget_lowest(folder: &Path) {
    let Ok(entries) = entries(folder) else {
        return;
    };
    let mut facts: Vec<(Version, std::path::PathBuf)> = entries
        .iter()
        .filter_map(|entry| Some((version_of(entry)?, entry.path())))
        .collect();
    facts.sort();
    let lower = facts
        .len()
        .saturating_sub(Limit::RuntimeVersions.max().saturating_add(1));
    for (_, path) in facts.drain(..lower) {
        remove_quietly(&path);
    }
}
