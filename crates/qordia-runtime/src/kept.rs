//! Copies of signed manifests, from which their desks open while the server is down (ADR 0017).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use qordia_audit::bare;
use qordia_core::{Limit, Timestamp};
use qordia_manifest::Integrity;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::files::read_file;
use crate::load::Fetched;

/// Most copies kept, as an address may change from day to day, such as with a token in its query.
const COPIES: usize = 32;

/// Most bytes of a copy: those of its manifest and signature, each a character to escape.
const COPY_BYTES: usize = 2 * (Limit::ManifestBytes.max() + Limit::SignatureBytes.max());

/// Where the runtime keeps a copy of each signed manifest it loaded, and what time it is.
#[derive(Clone, Copy, Debug)]
pub struct KeptManifests<'a> {
    /// The folder, which may not be there yet, or `None` to keep none.
    pub folder: Option<&'a Path>,
    /// Now.
    pub now: Timestamp,
}

/// A manifest as it loaded, with its signature, if it has one that policy wants.
pub(crate) struct Signed {
    pub(crate) manifest: Fetched,
    pub(crate) signature: Option<Vec<u8>>,
}

/// A copy, as its file has it.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Copy {
    /// Where the manifest came from, after any redirect, without what may be secret.
    url: String,
    /// When, in milliseconds since 1970.
    loaded_at: u64,
    manifest: String,
    signature: String,
}

impl KeptManifests<'_> {
    /// Keeps the manifest that just loaded from the address `asked`, in place of any copy before. If it
    /// cannot, none stays, as an older one is not how the desk last opened.
    pub(crate) fn keep(&self, asked: &Url, loaded: &Signed) {
        let (Some(folder), Some(file)) = (self.folder, self.file(asked)) else {
            return;
        };
        let kept = fs::create_dir_all(folder).and_then(|()| self.write(&file, loaded));
        if let Err(error) = kept {
            tracing::warn!(%error, "cannot keep a copy of the manifest to open the desk offline");
            self.forget(asked);
        }
        forget_oldest(folder);
    }

    /// The copy of the manifest at the address `asked`, and when it loaded.
    pub(crate) fn load(&self, asked: &Url) -> Option<(Signed, Timestamp)> {
        let copy = read_file(&self.file(asked)?, COPY_BYTES).ok()?;
        let copy: Copy = serde_json::from_slice(&copy).ok()?;
        let manifest = Fetched {
            url: Url::parse(&copy.url).ok()?,
            body: copy.manifest.into_bytes(),
        };
        let signed = Signed {
            manifest,
            signature: Some(copy.signature.into_bytes()),
        };
        Some((signed, Timestamp::from_millis(copy.loaded_at)))
    }

    /// Deletes the copy of the manifest at the address `asked`, if there is one.
    pub(crate) fn forget(&self, asked: &Url) {
        let Some(Err(error)) = self.file(asked).map(fs::remove_file) else {
            return;
        };
        if error.kind() != io::ErrorKind::NotFound {
            tracing::warn!(%error, "cannot delete the copy of a manifest");
        }
    }

    fn file(&self, asked: &Url) -> Option<PathBuf> {
        let name = Integrity::of(asked.as_str().as_bytes()).key();
        self.folder
            .map(|folder| folder.join(format!("{name}.json")))
    }

    /// Writes the copy of `loaded` to `file`, beside it first, so that `file` is always whole.
    fn write(&self, file: &Path, loaded: &Signed) -> io::Result<()> {
        let text = |bytes: &[u8]| str::from_utf8(bytes).map(str::to_owned);
        let signature = loaded.signature.as_deref().unwrap_or_default();
        let copy = Copy {
            url: bare(&loaded.manifest.url),
            loaded_at: self.now.as_millis(),
            manifest: text(&loaded.manifest.body).map_err(io::Error::other)?,
            signature: text(signature).map_err(io::Error::other)?,
        };
        let new = file.with_extension("new");
        fs::write(&new, serde_json::to_vec(&copy)?)?;
        fs::rename(&new, file)
    }
}

/// Deletes the oldest files of `folder` over [`COPIES`]. What it cannot delete, the next start tries.
fn forget_oldest(folder: &Path) {
    let Ok(files) = fs::read_dir(folder) else {
        return;
    };
    let files = files.flatten().filter_map(|file| {
        let written = file.metadata().and_then(|it| it.modified()).ok()?;
        Some((written, file.path()))
    });
    let mut files: Vec<(SystemTime, PathBuf)> = files.collect();
    files.sort();
    let over = files.len().saturating_sub(COPIES);
    for (_, file) in files.iter().take(over) {
        fs::remove_file(file).ok();
    }
}
