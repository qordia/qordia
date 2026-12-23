//! Loading the desk's manifest from where policy lets a desk open, or, while its server is down,
//! from the copy kept of it.

use core::time::Duration;

use qordia_audit::{Auditor, Event, Failure};
use qordia_core::{Classify, Limit, Timestamp};
use qordia_manifest::Manifest;
use qordia_policy::{Policies, PolicyError};
use qordia_types::audit_event_v1::AuditDesk;
use url::Url;

use super::{Fetch, Fetched, LoadError, Oversight, load_bytes, parsed};
use crate::kept::{KeptManifests, Signed};
use crate::policy::{LeftOut, admit, local_url, signature};
use crate::startup::ManifestSource;

/// A manifest that policy lets open.
struct Opened {
    manifest: Manifest,
    /// The `kid` of the key that signed it, if policy checked a signature.
    signed_by: Option<String>,
    /// When it loaded from its server, if this is the copy kept of it.
    kept_at: Option<Timestamp>,
    left_out: LeftOut,
}

/// Loads and checks the manifest from `source`, as policy allows, and has the auditor record
/// whether it loaded, naming the desk from then on. Nothing is fetched from a place where the
/// desk could not open; its signature is fetched when policy wants one; and the desk is judged by
/// the URL it loaded from, after any redirect. A local manifest is matched on its real path, with
/// links followed, and its relative paths resolve against that. Encoding and content are checked
/// by `qordia_manifest::parse`, and the desk is narrowed to what policy allows it.
///
/// A manifest from a URL whose signature policy checked is kept in `copies`, and loads from there,
/// checked again, while its server does not answer. With the manifest comes when the server last
/// gave it, if so.
///
/// # Errors
///
/// [`LoadError`] when the manifest cannot be read or fetched, is too large, or is invalid, or
/// policy does not let it open.
pub async fn load_manifest(
    source: &ManifestSource,
    oversight: Oversight<'_>,
    fetch: &impl Fetch,
    copies: KeptManifests<'_>,
) -> Result<(Manifest, Option<Timestamp>), LoadError> {
    let (policies, audit) = (oversight.policies, oversight.audit);
    let location = location(source, policies).inspect_err(|error| rejected(audit, None, error))?;
    let opened = open_manifest(&location, policies, fetch, copies)
        .await
        .inspect_err(|error| rejected(audit, Some(&location), error))?;
    let manifest = opened.manifest;
    audit.set_desk(AuditDesk {
        id: manifest.desk_id().to_owned(),
        name: Some(manifest.platform().name.clone()),
    });
    audit.record(&Event::ManifestLoaded {
        url: manifest.location(),
        signed_by: opened.signed_by.as_deref(),
        kept_at: opened.kept_at,
    });
    opened.left_out.record(audit);
    Ok((manifest, opened.kept_at))
}

/// The bytes of the manifest `source` names, read as a desk reads them, from where `policies` let
/// a desk open, for diagnostics: nothing is recorded, and no signature is checked.
///
/// # Errors
///
/// [`LoadError`] when the manifest cannot be read or fetched, is too large, or policy does not
/// let it open.
pub async fn manifest_bytes(
    source: &ManifestSource,
    policies: &Policies,
    fetch: &impl Fetch,
) -> Result<Vec<u8>, LoadError> {
    let location = location(source, policies)?;
    let read = read_manifest(&location, policies, fetch).await?;
    Ok(read.body)
}

/// The runtime's version the desk `source` names is made for, as far as is known before its user
/// confirms it: its file's, the kept copy's of one at a URL, or else, unless a link named it, as
/// any web page may, the one read from where `policies` let a desk open. `None` if it names none,
/// or this cannot tell.
pub async fn desk_pin(
    source: &ManifestSource,
    policies: &Policies,
    fetch: &impl Fetch,
    copies: KeptManifests<'_>,
) -> Option<semver::Version> {
    let location = location(source, policies).ok()?;
    let read = match copies.load(&location) {
        Some((kept, _)) => kept.manifest,
        None if source.is_from_link() => return None,
        None => read_manifest(&location, policies, fetch).await.ok()?,
    };
    let manifest = parsed(&read, qordia_manifest::parse).ok()?;
    manifest.runtime_version().cloned()
}

/// Where the manifest `source` names is: a local one on its real path, as policy sees it.
fn location(source: &ManifestSource, policies: &Policies) -> Result<Url, LoadError> {
    match source {
        ManifestSource::File(path) => local_url(path, policies),
        ManifestSource::Url { url, .. } => Ok(url.clone()),
    }
}

/// The bytes of the manifest at `location`, and where they came from after any redirect, from
/// where `policies` let a desk open.
async fn read_manifest(
    location: &Url,
    policies: &Policies,
    fetch: &impl Fetch,
) -> Result<Fetched, LoadError> {
    read_checked(location, |url| policies.may_open(url), fetch).await
}

/// The bytes of the file at `location`, at most a manifest's, and where they came from after any
/// redirect, once policy's `check` lets them come from there and from `location`.
pub(crate) async fn read_checked(
    location: &Url,
    check: impl Fn(&Url) -> Result<(), PolicyError>,
    fetch: &impl Fetch,
) -> Result<Fetched, LoadError> {
    check(location)?;
    let loaded = load_bytes(location, Limit::ManifestBytes.max(), fetch).await?;
    check(&loaded.url)?;
    Ok(loaded)
}

/// The manifest at `location`, as `policies` allow it, which `copies` then keep if its signature was
/// checked, or the copy they kept while its server does not answer.
async fn open_manifest(
    location: &Url,
    policies: &Policies,
    fetch: &impl Fetch,
    copies: KeptManifests<'_>,
) -> Result<Opened, LoadError> {
    let loaded = match read_signed(location, policies, fetch).await {
        Ok(loaded) => loaded,
        Err(error) if error.is_down() => {
            return open_copy(location, policies, copies).ok_or(error);
        }
        Err(error) => {
            if error.is_missing() {
                copies.forget(location);
            }
            return Err(error);
        }
    };
    let opened = checked(&loaded, policies, None)?;
    let may_open_again = policies.check_copy(Some(Duration::ZERO)).is_ok();
    if opened.signed_by.is_some() && location.scheme() != "file" && may_open_again {
        copies.keep(location, &loaded);
    } else {
        copies.forget(location);
    }
    Ok(opened)
}

/// The manifest at `location`, with its signature if policy wants one.
async fn read_signed(
    location: &Url,
    policies: &Policies,
    fetch: &impl Fetch,
) -> Result<Signed, LoadError> {
    let manifest = read_manifest(location, policies, fetch).await?;
    let signature = if policies.wants_signature(&manifest.url) {
        signature(&manifest.url, fetch).await?
    } else {
        None
    };
    Ok(Signed {
        manifest,
        signature,
    })
}

/// The manifest of `loaded`, a copy from `kept_at` if so, if `policies` let it open.
fn checked(
    loaded: &Signed,
    policies: &Policies,
    kept_at: Option<Timestamp>,
) -> Result<Opened, LoadError> {
    let Signed {
        manifest,
        signature,
    } = loaded;
    let signed_by = policies.check_manifest(&manifest.url, &manifest.body, signature.as_deref())?;
    let mut manifest = parsed(manifest, qordia_manifest::parse)?;
    let left_out = admit(&mut manifest, policies)?;
    Ok(Opened {
        manifest,
        signed_by,
        kept_at,
        left_out,
    })
}

/// The copy that `copies` kept of the manifest at `location`, if `policies`, which may have changed
/// since, let it open by its signature and its age. One that loaded later than now did so by a clock
/// that was wrong, so nothing tells its age.
fn open_copy(location: &Url, policies: &Policies, copies: KeptManifests<'_>) -> Option<Opened> {
    let (copy, kept_at) = copies.load(location)?;
    let age = (kept_at <= copies.now).then(|| copies.now.saturating_since(kept_at));
    policies
        .check_copy(age)
        .map_err(LoadError::from)
        .and_then(|()| checked(&copy, policies, Some(kept_at)))
        .inspect_err(|error| tracing::warn!(%error, "the copy of the manifest may not open"))
        .ok()
        .filter(|opened| opened.signed_by.is_some())
}

/// Has `audit` record that the manifest at `url` did not load, as `error` says.
fn rejected(audit: &Auditor, url: Option<&Url>, error: &LoadError) {
    let reason = error.to_string();
    let why = Failure {
        code: error.code(),
        reason: &reason,
    };
    audit.record(&Event::ManifestRejected { url, why });
}
