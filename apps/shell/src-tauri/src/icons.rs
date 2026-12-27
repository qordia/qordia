//! The icons the desk's manifest gives: its own, and those of its categories.

use std::collections::BTreeMap;

use futures_util::future::join;
use qordia_adapter_http::HttpFetch;
use qordia_adapter_tauri::icon;
use qordia_core::Limit;
use qordia_manifest::Manifest;
use qordia_runtime::{load_bytes, load_category_icons, theme_app_icon};
use qordia_theme::ThemeStack;
use tauri::image::Image;
use url::Url;

/// The icons of a desk.
pub(crate) struct Icons {
    /// Its own, or `None` to keep the runtime's when there is none or it is unusable.
    pub(crate) desk: Option<Image<'static>>,
    /// Those of its categories, by category key.
    pub(crate) categories: BTreeMap<String, Url>,
}

impl Icons {
    /// Those `manifest` gives, read at once.
    pub(crate) async fn load(manifest: &Manifest, fetch: &HttpFetch) -> Self {
        let all = join(own(manifest, fetch), load_category_icons(manifest, fetch));
        let (desk, categories) = all.await;
        Self { desk, categories }
    }

    /// The icon of the desk's windows: its own, else its theme's app icon, else `None` for the
    /// runtime's.
    pub(crate) fn of_windows(&self, theme: Option<&ThemeStack>) -> Option<Image<'static>> {
        let own = self.desk.clone();
        own.or_else(|| icon(&theme_app_icon(theme?)?))
    }
}

async fn own(manifest: &Manifest, fetch: &HttpFetch) -> Option<Image<'static>> {
    let url = manifest.platform().icon.as_ref()?;
    let loaded = load_bytes(url, Limit::IconBytes.max(), fetch).await;
    let bytes = loaded
        .inspect_err(|error| tracing::warn!(%error, "cannot load the desk icon"))
        .ok()?;
    icon(&bytes.body)
}
