//! The icons that the dock shows of categories and of modules' dock items, read when the desk opens
//! into `data:` URLs. A module's files are served on its own scheme, whose URLs differ between
//! systems, and the desk's are not served at all, so a dock in another module's page could not name
//! them.

use std::collections::BTreeMap;
use std::path::PathBuf;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use futures_util::future::{OptionFuture, join, join_all};
use qordia_core::Limit;
use qordia_manifest::{Manifest, image_type};
use qordia_modules::{Contributed, Registry};
use url::Url;

use crate::files::inside;
use crate::folders::folder_of;
use crate::load::{Fetch, LoadError, load_bytes};

/// The icons of the dock items of `registry`, all read at once, as `data:` URLs by item id: the one
/// that the desk whose manifest is at `desk` gives the item, else its module's. One that cannot be
/// read, or is larger than [`Limit::DockIconBytes`], is left out, with a warning.
pub(crate) async fn read_icons(
    registry: &Registry,
    desk: &Url,
    fetch: &impl Fetch,
) -> BTreeMap<String, Url> {
    let items = registry.dock_items().iter();
    let items = items.filter_map(|Contributed { module, item }| {
        let loaded = registry.module(module)?;
        let own = item.icon.as_ref();
        let own = own.map(|icon| data_url(&item.id, &loaded.module.folder, icon, fetch));
        let desks = loaded.entry.icons.get(&item.id);
        let desks = desks.map(|icon| data_url(&item.id, desk, icon, fetch));
        Some(async move {
            // Both at once, so that a desk's icon that does not load costs no more time.
            let both = join(OptionFuture::from(desks), OptionFuture::from(own));
            let (desks, own) = both.await;
            Some((item.id.clone(), desks.flatten().or(own.flatten())?))
        })
    });
    join_all(items).await.into_iter().flatten().collect()
}

/// The icons of the categories that `manifest` describes, read as those of dock items are, by the
/// category's key.
pub async fn load_category_icons(manifest: &Manifest, fetch: &impl Fetch) -> BTreeMap<String, Url> {
    let icons = manifest.categories().iter().filter_map(|category| {
        let icon = category.icon.as_ref()?;
        Some(async move {
            let icon = data_url(&category.key, manifest.location(), icon, fetch).await?;
            Some((category.key.clone(), icon))
        })
    });
    join_all(icons).await.into_iter().flatten().collect()
}

/// The icon at `icon` as a `data:` URL, or `None`, logged as the icon of `what`, when it cannot be
/// read. `from` is the folder it must be in if it is a file, or the manifest there.
async fn data_url(what: &str, from: &Url, icon: &Url, fetch: &impl Fetch) -> Option<Url> {
    // Manifests take only icons of a type we know.
    let media = image_type(icon)?;
    let read = read(from, icon, fetch).await;
    let body = read
        .inspect_err(|error| tracing::warn!(what, %error, "an icon of the dock is left out"))
        .ok()?;
    // A base64 `data:` URL always parses.
    Url::parse(&format!("data:{media};base64,{}", STANDARD.encode(body))).ok()
}

/// The bytes of the icon at `icon`, which a manifest at or in `from` names. A file must be in that
/// folder once links are followed, so that a link cannot show a page a file from elsewhere.
async fn read(from: &Url, icon: &Url, fetch: &impl Fetch) -> Result<Vec<u8>, LoadError> {
    let at = if icon.scheme() == "file" {
        let path = |url: &Url| {
            url.to_file_path()
                .unwrap_or_else(|()| PathBuf::from(url.path()))
        };
        let failed = |source| LoadError::Read {
            path: path(icon),
            source,
        };
        let root = path(&folder_of(from)).canonicalize().map_err(failed)?;
        let real = inside(&root, &path(icon)).map_err(failed)?;
        // A canonical path is absolute, so it has a URL.
        Url::from_file_path(real).map_err(|()| failed(std::io::Error::other("no file URL")))?
    } else {
        icon.clone()
    };
    Ok(load_bytes(&at, Limit::DockIconBytes.max(), fetch)
        .await?
        .body)
}
