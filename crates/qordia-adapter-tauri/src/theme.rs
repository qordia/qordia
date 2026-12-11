//! Serves the desk's theme under the scheme `qordia-theme`: only the files its package names as
//! assets, each with a content type fixed by its extension and a policy under which nothing runs,
//! so that an SVG runs no script even when a window opens it.

use std::path::Path;
use std::sync::Arc;

use percent_encoding::percent_decode_str;
use qordia_theme::{Assets, SourceError, ThemeFiles, ThemeStack};
use tauri::http::{HeaderValue, Method, StatusCode, header};
use tauri::{Builder, Runtime};
use url::Url;

use crate::bundle::{Served, content_type, found, register, status};
use crate::scheme_origin;

/// The scheme of the theme's assets.
pub(crate) const THEME_SCHEME: &str = "qordia-theme";

/// What every asset is served under: no script, no other file.
const POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'";

/// Registers the scheme of the theme's assets: those of `theme`'s package, when it can read
/// their files; else the scheme serves nothing.
pub fn serve_theme<R: Runtime>(builder: Builder<R>, theme: Option<&ThemeStack>) -> Builder<R> {
    let served = theme.and_then(|theme| {
        let files = theme.files()?.clone();
        Some(Arc::new((theme.package().assets().clone(), files)))
    });
    register(builder, THEME_SCHEME.to_owned(), move |method, path| {
        serve(served.as_deref(), method, path)
    })
}

/// The address of the theme's file at `file`, such as `assets/acme sans.woff2`, as pages load it.
pub(crate) fn theme_file_url(file: &str) -> Option<String> {
    let mut url = Url::parse(&scheme_origin(THEME_SCHEME)).ok()?;
    url.path_segments_mut()
        .ok()?
        .clear()
        .extend(file.split('/'));
    Some(url.into())
}

/// The response to one request for the asset at `path` of `served`.
fn serve(served: Option<&(Assets, ThemeFiles)>, method: &Method, path: &str) -> Served {
    if method != Method::GET {
        return status(StatusCode::METHOD_NOT_ALLOWED);
    }
    // Only a path the theme's assets name matches, so none leaves its folder, however long.
    let asked = served.and_then(|(assets, files)| {
        let path = percent_decode_str(path.strip_prefix('/')?)
            .decode_utf8()
            .ok()?;
        assets.file(&path).map(|file| (assets, file, files))
    });
    let Some((assets, file, files)) = asked else {
        return status(StatusCode::NOT_FOUND);
    };
    let body = match files.asset(file) {
        Ok(body) => body,
        Err(SourceError::TooLarge) => return status(StatusCode::PAYLOAD_TOO_LARGE),
        Err(error) => {
            tracing::warn!(%error, %file, "cannot read the theme's asset");
            return status(StatusCode::NOT_FOUND);
        }
    };
    let mut response = found(body, content_type(Path::new(file.as_str())));
    let headers = response.headers_mut();
    let policy = HeaderValue::from_static(POLICY);
    headers.insert(header::CONTENT_SECURITY_POLICY, policy);
    // Pages of other origins load fonts, so these alone are served to any origin.
    if assets.fonts.iter().any(|font| &font.file == file) {
        let anyone = HeaderValue::from_static("*");
        headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, anyone);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use qordia_theme::{MemoryTheme, ThemeFile};

    fn served() -> (Assets, ThemeFiles) {
        let file = |path: &str| ThemeFile::parse(path).unwrap();
        let assets = Assets {
            logo: Some(file("assets/logo.svg")),
            fonts: vec![qordia_theme::Font {
                family: "Acme Sans".to_owned(),
                file: file("assets/acme sans.woff2"),
                weight: "400".to_owned(),
                italic: false,
            }],
            ..Assets::default()
        };
        let mut files = MemoryTheme::default();
        files.insert("assets/logo.svg", b"<svg/>".to_vec());
        files.insert("assets/acme sans.woff2", b"font".to_vec());
        files.insert("assets/extra.js", b"steal()".to_vec());
        files.insert("qordia-theme.json", b"{}".to_vec());
        (assets, ThemeFiles::new(files))
    }

    fn header(response: &Served, name: header::HeaderName) -> Option<&str> {
        response.headers().get(name).and_then(|v| v.to_str().ok())
    }

    #[test]
    fn only_the_themes_assets_are_served_and_nothing_in_them_runs() {
        let served = served();
        let get = |path: &str| serve(Some(&served), &Method::GET, path);
        let logo = get("/assets/logo.svg");
        assert_eq!(logo.status(), StatusCode::OK);
        assert_eq!(logo.body().as_ref(), b"<svg/>");
        assert_eq!(header(&logo, header::CONTENT_TYPE), Some("image/svg+xml"));
        assert_eq!(header(&logo, header::CONTENT_SECURITY_POLICY), Some(POLICY));
        assert_eq!(header(&logo, header::ACCESS_CONTROL_ALLOW_ORIGIN), None);
        let font = get("/assets/acme%20sans.woff2");
        assert_eq!(header(&font, header::CONTENT_TYPE), Some("font/woff2"));
        let anyone = header(&font, header::ACCESS_CONTROL_ALLOW_ORIGIN);
        assert_eq!(anyone, Some("*"), "pages of any origin load fonts");
        for other in ["/assets/extra.js", "/qordia-theme.json", "/", "/../x"] {
            assert_eq!(get(other).status(), StatusCode::NOT_FOUND, "{other}");
        }
        let post = serve(Some(&served), &Method::POST, "/assets/logo.svg");
        assert_eq!(post.status(), StatusCode::METHOD_NOT_ALLOWED);
        let none = serve(None, &Method::GET, "/assets/logo.svg");
        assert_eq!(none.status(), StatusCode::NOT_FOUND, "no theme's files");
    }

    #[test]
    fn an_asset_that_cannot_be_read_is_not_found_and_one_too_large_is_refused() {
        let (mut assets, _) = served();
        assets.splash = Some(ThemeFile::parse("assets/huge.png").unwrap());
        let mut files = MemoryTheme::default();
        let huge = vec![0; qordia_core::Limit::ThemeAssetBytes.max() + 1];
        files.insert("assets/huge.png", huge);
        let served = (assets, ThemeFiles::new(files));
        let get = |path: &str| serve(Some(&served), &Method::GET, path).status();
        assert_eq!(get("/assets/huge.png"), StatusCode::PAYLOAD_TOO_LARGE);
        assert_eq!(get("/assets/logo.svg"), StatusCode::NOT_FOUND);
    }

    #[test]
    fn a_theme_files_address_is_on_the_themes_scheme_and_serves_it_however_long() {
        let url = theme_file_url("assets/acme sans#1.woff2").unwrap();
        let origin = scheme_origin(THEME_SCHEME);
        assert_eq!(url, format!("{origin}/assets/acme%20sans%231.woff2"));

        let name = "フ".repeat(300);
        let long = format!("assets/{name}.woff2");
        assert!(long.len() > 900 && ThemeFile::parse(&long).is_ok());
        let (mut assets, _) = served();
        assets.splash = Some(ThemeFile::parse(&long).unwrap());
        let mut files = MemoryTheme::default();
        files.insert(long.clone(), b"long".to_vec());
        let served = (assets, ThemeFiles::new(files));
        let url = Url::parse(&theme_file_url(&long).unwrap()).unwrap();
        let response = serve(Some(&served), &Method::GET, url.path());
        assert_eq!(response.body().as_ref(), b"long");
    }
}
