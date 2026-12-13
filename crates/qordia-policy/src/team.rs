//! The team's defaults, which a desk's manifest names: where policy lets them come from.

use url::Url;

use crate::decide::Policies;
use crate::error::{PolicyError, place_refusal};

impl Policies {
    /// Whether the desk may use the team's defaults from `url`: those its manifest pins by their
    /// integrity, as policy admitted the manifest, or those from a place every level allows by
    /// itself, as nothing signs them.
    ///
    /// # Errors
    ///
    /// [`PolicyError::Refused`] by `AllowedManifestUrls` or `RequireSignedManifest`.
    pub fn check_team(&self, url: &Url, pinned: bool) -> Result<(), PolicyError> {
        if pinned {
            return Ok(());
        }
        match self.levels.iter().find(|s| !s.allows_place(url)) {
            Some(settings) => Err(place_refusal(
                settings,
                &format!("the team's defaults at {url}"),
                "the manifest does not pin them",
                "pin them with `team.integrity` in the desk's manifest",
            )),
            None => Ok(()),
        }
    }
}
