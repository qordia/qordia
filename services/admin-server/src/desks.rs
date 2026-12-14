//! The desks that the service serves: those whose manifests IT signed.

use std::io::ErrorKind::{InvalidFilename, NotADirectory, NotFound};
use std::path::PathBuf;

use qordia_adapter_http::under;
use qordia_core::Limit;
use qordia_manifest::{MANIFEST_FILE, Manifest, is_plain_name};
use qordia_permissions::bundle_file;
use qordia_policy::{Policies, Read};
use qordia_runtime::{ReadError, inside, read_file};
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

/// A desk's folder, where its signature is good.
struct Signed {
    folder: PathBuf,
    manifest: Vec<u8>,
    /// Where a desk loads the manifest from.
    url: Url,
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
        if service.cannot_be_a_base() {
            return Err("the service's URL has no path".to_owned());
        }
        Ok(Self {
            folder,
            url: under(service, ["desks"]),
            policies,
        })
    }

    /// The desk in the folder `name`, as it is now. This blocks.
    pub(crate) fn open(&self, name: &str) -> Result<Manifest, Refusal> {
        let signed = self.signed(name)?;
        let manifest = qordia_manifest::parse(&signed.manifest, &signed.url);
        manifest.map_err(|error| broken(name, &error.to_string()))
    }

    /// The file that `path` of a request names in the folder `name`, as it does on a desk that has
    /// the files itself. This blocks.
    pub(crate) fn file(&self, name: &str, path: &str) -> Result<PathBuf, Refusal> {
        let folder = self.signed(name)?.folder;
        let file = bundle_file(path).map_err(|_| Refusal::NotFound)?;
        // On Windows, `GIT~1` may be `.git`.
        let hidden = |part: &str| part.starts_with('.') || (cfg!(windows) && part.contains('~'));
        if file.split('/').any(hidden) {
            return Err(Refusal::NotFound);
        }
        let root = folder.canonicalize();
        let file = root.and_then(|root| inside(&root, &folder.join(file)));
        let file = file.ok().filter(|file| file.is_file());
        file.ok_or(Refusal::NotFound)
    }

    /// The folder `name`, once the signature of its manifest is checked.
    fn signed(&self, name: &str) -> Result<Signed, Refusal> {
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
        let manifest = file(MANIFEST_FILE, Limit::ManifestBytes)?.ok_or(Refusal::NotFound)?;
        let signature = file(&format!("{MANIFEST_FILE}.jws"), Limit::SignatureBytes)?;
        let url = under(&self.url, [name, MANIFEST_FILE]);
        self.policies
            .check_manifest(&url, &manifest, signature.as_deref())
            .map_err(|error| broken(name, &error.to_string()))?;
        Ok(Signed {
            folder,
            manifest,
            url,
        })
    }
}

fn broken(name: &str, error: &str) -> Refusal {
    Refusal::Broken(format!("the desk in {name}: {error}"))
}
