//! Fetching a release, checking it and keeping it; and reading a channel's file.

use std::collections::BTreeSet;

use futures_util::future::try_join;
use qordia_core::{Classify, ErrorCode, Limit, hex};
use qordia_modules::tgz_files_within;
use qordia_policy::{Check, FoundFile, RUNTIME_FOLDER, check_runtime_files, verify_release};
use qordia_releases::{Release, ReleaseFile, RuntimeStore, StoreError};
use qordia_types::policy_v1::UpdateChannel;
use qordia_types::runtime_channel_v1::RuntimeChannel;
use qordia_types::runtime_release_v1::PlatformRuntime;
use semver::Version;
use sha2::{Digest, Sha256};
use url::Url;

use super::Releases;
use super::runtimes::measured;
use crate::load::{Fetch, LoadError, load_bytes};

/// Why a release, or a channel's file, was not fetched, or the release not kept.
#[derive(Debug, thiserror::Error)]
pub enum ReleaseError {
    /// It could not be fetched.
    #[error(transparent)]
    Load(Box<LoadError>),
    /// It is not as its release signed it, not signed by a key trusted, or not readable.
    #[error("{0}")]
    Refused(String),
    /// It could not be kept, or recorded.
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl Classify for ReleaseError {
    fn code(&self) -> ErrorCode {
        match self {
            Self::Load(error) => error.code(),
            Self::Refused(_) => ErrorCode::InvalidInput,
            Self::Store(_) => ErrorCode::Unavailable,
        }
    }
}

impl<S: RuntimeStore, F: Fetch> Releases<'_, S, F> {
    /// Fetches the release of `version`, verifies it, checks its files and keeps them, then
    /// records it verified and the versions it withdraws bad.
    pub(super) async fn fetch_release(&self, version: &Version) -> Result<(), ReleaseError> {
        let runtimes = &self.runtimes;
        let name = format!("v{version}/qordia-runtime-{version}.json");
        let (statement, signature) = try_join(
            self.get(self.releases, &name, Limit::RuntimeStatementBytes),
            self.get(self.releases, &format!("{name}.jws"), Limit::SignatureBytes),
        )
        .await?;
        let (keys, platform) = (runtimes.keys, runtimes.platform);
        let verified = verify_release(&statement, &signature, keys, version, platform)
            .map_err(|refused| ReleaseError::Refused(refused.to_string()))?;
        let tarball = format!("v{version}/qordia-runtime-{platform}-{version}.tgz");
        let packed = self
            .get(self.releases, &tarball, Limit::RuntimeBytes)
            .await?;
        let files = runtime_files(&packed, &verified.runtime).map_err(ReleaseError::Refused)?;
        drop(packed);
        let release = Release {
            version: version.clone(),
            statement,
            signature,
            files,
        };
        runtimes.store.keep(&release)?;
        // Kept, it is fetched: what is not recorded now is learned as it is next chosen.
        if let Err(error) = runtimes.learn(version, &verified.withdrawn, None) {
            tracing::warn!(%version, %error, "what a release says was not recorded");
        }
        Ok(())
    }

    /// The version that `name`, a file of `channel`, offers.
    pub(super) async fn offered(
        &self,
        channel: UpdateChannel,
        name: &str,
    ) -> Result<Version, ReleaseError> {
        let body = self
            .get(self.channels, name, Limit::RuntimeChannelBytes)
            .await?;
        let refused = |why: String| ReleaseError::Refused(format!("{name} {why}"));
        let file: RuntimeChannel = serde_json::from_slice(&body)
            .map_err(|error| refused(format!("is not a channel's file: {error}")))?;
        if file.channel != channel {
            return Err(refused(format!("is the file of {}", file.channel)));
        }
        let raw = file.version;
        Version::parse(&raw).map_err(|error| refused(format!("names {raw}: {error}")))
    }

    /// The body of `path` in the folder `base`, of at most `most` bytes.
    async fn get(&self, base: &Url, path: &str, most: Limit) -> Result<Vec<u8>, ReleaseError> {
        let mut folder = base.clone();
        if !folder.path().ends_with('/') {
            folder.set_path(&format!("{}/", base.path()));
        }
        let url = folder
            .join(path)
            .map_err(|error| ReleaseError::Refused(format!("{path} in {base}: {error}")))?;
        let fetched = load_bytes(&url, most.max(), self.fetch).await;
        Ok(fetched
            .map_err(|error| ReleaseError::Load(Box::new(error)))?
            .body)
    }
}

/// The files of the runtime in its package's `.tgz`, `packed`, if they are exactly those `runtime`
/// lists, each of its size and SHA-256. The sizes are checked first, so that only files of the
/// right sizes are hashed.
fn runtime_files(packed: &[u8], runtime: &PlatformRuntime) -> Result<Vec<ReleaseFile>, String> {
    let packed = tgz_files_within(packed, Limit::RuntimeFiles, Limit::RuntimeBytes)?;
    let inside = |(path, bytes): (String, Vec<u8>)| {
        let path = path.strip_prefix(RUNTIME_FOLDER)?.strip_prefix('/')?;
        Some((path.to_owned(), bytes))
    };
    let files: Vec<(String, Vec<u8>)> = packed.into_iter().filter_map(inside).collect();
    let size = |(path, bytes): &(String, Vec<u8>)| measured((path.clone(), bytes.len() as u64));
    let sizes: Vec<FoundFile> = files.iter().map(size).collect();
    check_runtime_files(runtime, &sizes, Check::Start)?;
    let hash = |(found, (_, bytes)): (FoundFile, &(String, Vec<u8>))| FoundFile {
        sha256: Some(hex(&Sha256::digest(bytes))),
        ..found
    };
    let hashed: Vec<FoundFile> = sizes.into_iter().zip(&files).map(hash).collect();
    check_runtime_files(runtime, &hashed, Check::Keep)?;
    let mut programs: BTreeSet<&str> = runtime
        .files
        .iter()
        .filter(|file| file.executable == Some(true))
        .map(|file| file.path.as_str())
        .collect();
    programs.insert(&runtime.program);
    let file = |(path, bytes): (String, Vec<u8>)| ReleaseFile {
        executable: programs.contains(path.as_str()),
        path,
        bytes,
    };
    Ok(files.into_iter().map(file).collect())
}
