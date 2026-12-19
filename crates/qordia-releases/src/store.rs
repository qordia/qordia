//! The `RuntimeStore` port: where the runtimes, and the facts recorded of them, are kept.

use qordia_core::Timestamp;
use qordia_types::policy_v1::UpdateChannel;
use semver::Version;

use crate::facts::{Facts, Kept};

/// A fact to record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fact {
    /// The version's release was verified, and the runtime kept.
    Verified(Version),
    /// The version is no longer chosen.
    Bad(Version),
    /// A desk on the version was up: the runtime records it.
    Up(Version),
    /// The channel was checked for an update.
    Checked(UpdateChannel),
}

/// What a kept copy holds, as found.
#[derive(Debug, PartialEq, Eq)]
pub struct Listing {
    /// Its release's statement, of at most
    /// [`Limit::RuntimeStatementBytes`](qordia_core::Limit::RuntimeStatementBytes).
    pub statement: Vec<u8>,
    /// The statement's signature, of at most
    /// [`Limit::SignatureBytes`](qordia_core::Limit::SignatureBytes).
    pub signature: Vec<u8>,
    /// The path and size of each file of its runtime, in no order: at most
    /// [`Limit::RuntimeFiles`](qordia_core::Limit::RuntimeFiles).
    pub found: Vec<(String, u64)>,
}

/// A release whose files were checked, to keep.
#[derive(Clone, Debug)]
pub struct Release {
    /// Its version.
    pub version: Version,
    /// Its statement.
    pub statement: Vec<u8>,
    /// The statement's signature.
    pub signature: Vec<u8>,
    /// Each file of its runtime.
    pub files: Vec<ReleaseFile>,
}

/// A file of a runtime.
#[derive(Clone, Debug)]
pub struct ReleaseFile {
    /// Its path in the runtime's folder, with `/`.
    pub path: String,
    /// What it holds.
    pub bytes: Vec<u8>,
    /// Whether it is a program, which the store lets run where that is a file's mode.
    pub executable: bool,
}

/// Why the store failed.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct StoreError(pub String);

/// Keeps the runtimes, and the facts recorded of them.
pub trait RuntimeStore: Send + Sync {
    /// Each copy kept, by an installer or in the user's folder, so a version both keep is listed
    /// twice. [`highest_kept`](crate::highest_kept) counts them.
    ///
    /// # Errors
    ///
    /// When they cannot be listed.
    fn kept(&self) -> Result<Vec<Kept>, StoreError>;

    /// The facts recorded, with when `channel` was last checked. [`Facts::capped`] counts them.
    ///
    /// # Errors
    ///
    /// When they cannot be read.
    fn facts(&self, channel: UpdateChannel) -> Result<Facts, StoreError>;

    /// What the copy `kept` holds, or why it is not whole, such as a statement that is missing or
    /// too large, or more files than a runtime holds, so that it is removed.
    ///
    /// # Errors
    ///
    /// When it cannot be read now, such as a file another program has open, so that it is passed
    /// over and kept.
    fn listing(&self, kept: &Kept) -> Result<Result<Listing, String>, StoreError>;

    /// Keeps `release` in the user's folder, unless a copy is there: whole, or not at all.
    ///
    /// # Errors
    ///
    /// When it cannot be kept.
    fn keep(&self, release: &Release) -> Result<(), StoreError>;

    /// Records `fact` at `at`. Recording a fact again records the time again.
    ///
    /// # Errors
    ///
    /// When it cannot be recorded.
    fn record(&self, fact: &Fact, at: Timestamp) -> Result<(), StoreError>;

    /// Removes the copy of `version` in the user's folder, if there is one.
    ///
    /// # Errors
    ///
    /// When it cannot be removed.
    fn remove(&self, version: &Version) -> Result<(), StoreError>;
}
