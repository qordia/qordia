//! The desks whose roles the service knows, from the manifests that the desks open.

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::Path;

use qordia_auth::Claims;
use qordia_manifest::{MANIFEST_FILE, Roles, parse_auth};
use qordia_workspace::{Member, PlatformId};

/// The roles of each desk.
#[derive(Default)]
pub(crate) struct Desks(BTreeMap<PlatformId, Roles>);

impl Desks {
    /// The desks in `folder`, which has a folder for each with its `qordia.json`.
    ///
    /// # Errors
    ///
    /// When a manifest cannot be read, two are of one desk, or the users of one sign in elsewhere
    /// than at `issuer`.
    pub(crate) fn read(folder: &Path, issuer: &str) -> Result<Self, Box<dyn Error>> {
        let mut desks = BTreeMap::new();
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            // Kubernetes keeps what it mounts in folders that start with a dot.
            let hidden = entry.file_name().to_string_lossy().starts_with('.');
            if hidden || !entry.path().is_dir() {
                continue;
            }
            let file = entry.path().join(MANIFEST_FILE);
            let (desk, roles) =
                roles_in(&file, issuer).map_err(|error| format!("{}: {error}", file.display()))?;
            if desks.insert(desk.clone(), roles).is_some() {
                return Err(format!("two manifests are of the desk `{desk}`").into());
            }
        }
        Ok(Self(desks))
    }

    /// Whether the service knows the roles of any desk.
    pub(crate) fn any(&self) -> bool {
        !self.0.is_empty()
    }

    /// Who the user with the access token `claims` is on `desk`. On a desk the service does not
    /// know, and with a token that does not have the desk's claim, they have no role.
    pub(crate) fn member(&self, desk: &PlatformId, claims: &Claims) -> Member {
        let Some(desk) = self.0.get(desk) else {
            return Member::default();
        };
        let roles = claims.granted(desk).unwrap_or_default();
        let admin = !roles.is_disjoint(&desk.admins);
        Member {
            roles,
            manages: admin.then(|| desk.grants.keys().cloned().collect()),
        }
    }
}

/// The desk whose manifest is `file`, and its roles.
fn roles_in(file: &Path, issuer: &str) -> Result<(PlatformId, Roles), Box<dyn Error>> {
    let (desk, auth) = parse_auth(&fs::read(file)?)?;
    let auth = auth.filter(|auth| auth.issuer == issuer);
    let auth = auth.ok_or_else(|| format!("the users of `{desk}` do not sign in at {issuer}"))?;
    Ok((desk, auth.roles.unwrap_or_default()))
}
