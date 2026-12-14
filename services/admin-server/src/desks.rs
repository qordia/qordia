//! The desks that the service serves: those whose manifests IT signed.

use std::io::ErrorKind::{InvalidFilename, NotADirectory, NotFound};
use std::path::PathBuf;

use qordia_core::Limit;
use qordia_manifest::{MANIFEST_FILE, Manifest, is_plain_name};
use qordia_policy::{Policies, Read};
use qordia_runtime::{ReadError, read_file};
use serde_json::json;
use url::Url;

use crate::refusal::Refusal;

/// The desks in a folder, which has one for each with its `qordia.json` and the files that names.
pub(crate) struct Desks {
    folder: PathBuf,
    /// Where a desk loads the folder from.
    url: Url,
    /// What trusts a signature, as it does on a desk that only opens signed ones.
    policies: Policies,
}

/// A desk whose signature is good.
pub(crate) struct Desk {
    /// Its folder.
    pub(crate) folder: PathBuf,
    pub(crate) manifest: Manifest,
}

impl Desks {
    /// The desks in `folder`, which they load from `service`, a URL that this service is at, if one
    /// of `keys` signed them: public keys as `qordia manifest keygen` prints them, one a line.
    ///
    /// # Errors
    ///
    /// Why a key cannot be used, or when there is none.
    pub(crate) fn new(folder: PathBuf, service: &Url, keys: &str) -> Result<Self, String> {
        let keys = keys.lines().map(str::trim);
        let keys: Vec<&str> = keys.filter(|key| !key.is_empty()).collect();
        if keys.is_empty() {
            return Err("there is no key that signs desks".to_owned());
        }
        let policy = json!({ "RequireSignedManifest": true, "ManifestSigningKeys": keys });
        let read = Read {
            machine: Some(policy),
            user: None,
        };
        let policies = Policies::parse(&read).map_err(|error| error.to_string())?;
        if let Some(issue) = policies.issues().first() {
            return Err(issue.to_string());
        }
        let url = under(service, &["desks"]).ok_or("the service's URL has no path")?;
        Ok(Self {
            folder,
            url,
            policies,
        })
    }

    /// The desk in the folder `name`, as it is now. This blocks.
    pub(crate) fn open(&self, name: &str) -> Result<Desk, Refusal> {
        // Kubernetes keeps what it mounts in folders that start with a dot.
        if !is_plain_name(name) || name.starts_with('.') {
            return Err(Refusal::NotFound);
        }
        let folder = self.folder.join(name);
        let file = |name: &str, limit: Limit| match read_file(&folder.join(name), limit.max()) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(ReadError::Io(error))
                if matches!(error.kind(), NotFound | NotADirectory | InvalidFilename) =>
            {
                Ok(None)
            }
            Err(error) => Err(Refusal::Broken(error.to_string())),
        };
        let bytes = file(MANIFEST_FILE, Limit::ManifestBytes)?.ok_or(Refusal::NotFound)?;
        let signature = file(&format!("{MANIFEST_FILE}.jws"), Limit::SignatureBytes)?;
        let broken = |error: String| Refusal::Broken(format!("the desk in {name}: {error}"));
        let url = under(&self.url, &[name, MANIFEST_FILE]).ok_or(Refusal::NotFound)?;
        self.policies
            .check_manifest(&url, &bytes, signature.as_deref())
            .map_err(|error| broken(error.to_string()))?;
        let manifest =
            qordia_manifest::parse(&bytes, &url).map_err(|error| broken(error.to_string()))?;
        Ok(Desk { folder, manifest })
    }
}

/// `base` with `segments` after its path.
fn under(base: &Url, segments: &[&str]) -> Option<Url> {
    let mut url = base.clone();
    url.path_segments_mut()
        .ok()?
        .pop_if_empty()
        .extend(segments);
    Some(url)
}
