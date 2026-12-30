//! Serves the desk's theme under the scheme `qordia-theme`: the desk's own pages in it, and only
//! the files its package names as assets, each with a content type fixed by its extension and a
//! policy under which nothing runs, so that an SVG runs no script even when a window opens it. The strip
//! of tabs alone has a script, and only its own windows get it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use percent_encoding::percent_decode_str;
use qordia_theme::{Assets, SourceError, ThemeFile, ThemeFiles, ThemeStack, default_theme};
use tauri::http::{HeaderValue, Method, StatusCode, header};
use tauri::{Builder, Runtime};
use url::Url;

use crate::brand::Brand;
use crate::bundle::{HTML, Served, content_type, found, register, status};
use crate::own_pages::{OwnPages, own_pages};
use crate::scheme_origin;
use crate::strip_page::{SCRIPT, SCRIPT_PATH, is_strip};

/// The scheme of the theme's assets and the desk's own pages.
pub(crate) const THEME_SCHEME: &str = "qordia-theme";

/// What every asset is served under: no script, no other file.
const POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'";
/// What the desk's pages are served under: no script, and only the theme's images and fonts.
const PAGE_POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'; img-src 'self'; \
                           font-src 'self'; frame-ancestors 'none'";
/// What a strip's page is served under: its own script, which calls the runtime, and the icons of apps,
/// from wherever those have them.
const STRIP_POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'unsafe-inline'; \
                            connect-src ipc: http://ipc.localhost; img-src 'self' http: https: data:; \
                            font-src 'self'; frame-ancestors 'none'";

/// What the scheme serves.
struct Shown {
    pages: Arc<OwnPages>,
    assets: Option<(Assets, ThemeFiles)>,
}

/// Registers the scheme of the theme: the pages of the desk named `desk`, on the runtime at
/// `version`, in `theme`, or Qordia's default theme when it has none; and the assets of `theme`'s
/// package, when it can read their files. The About page links to the licences in the file
/// `notices`, if there is one. Manages the [`Brand`] that the splash and the tray's About item need,
/// so neither shows without it.
pub fn serve_theme<R: Runtime>(
    builder: Builder<R>,
    theme: Option<&ThemeStack>,
    desk: &str,
    version: &str,
    notices: Option<PathBuf>,
) -> Builder<R> {
    let plain = theme.is_none().then(default_theme).and_then(Result::ok);
    let plain = plain.map(ThemeStack::plain);
    let Some(theme) = theme.or(plain.as_ref()) else {
        return builder;
    };
    let pages = Arc::new(own_pages(theme, desk, version).with_notices(notices));
    let shown = Arc::new(Shown {
        pages: Arc::clone(&pages),
        assets: theme
            .files()
            .map(|files| (theme.package().assets().clone(), files.clone())),
    });
    let builder = builder.manage(Brand::new(theme, pages));
    let respond =
        move |label: &str, method: &Method, path: &str| serve(&shown, label, method, path);
    register(builder, THEME_SCHEME.to_owned(), respond)
}

/// The address of the theme's file at `file`, such as `assets/acme sans.woff2`, as pages load it.
pub(crate) fn theme_file_url(file: &str) -> Option<String> {
    theme_file(file).map(String::from)
}

/// The path of the theme's file `file` on its scheme, as the desk's pages there load it.
pub(crate) fn theme_file_path(file: &ThemeFile) -> Option<String> {
    theme_file(file.as_str()).map(|url| url.path().to_owned())
}

fn theme_file(file: &str) -> Option<Url> {
    let mut url = Url::parse(&scheme_origin(THEME_SCHEME)).ok()?;
    url.path_segments_mut()
        .ok()?
        .clear()
        .extend(file.split('/'));
    Some(url)
}

/// The response to one request of the webview labelled `label` for the page or asset at `path` of
/// `shown`.
fn serve(shown: &Shown, label: &str, method: &Method, path: &str) -> Served {
    if method != Method::GET {
        return status(StatusCode::METHOD_NOT_ALLOWED);
    }
    let is_strip = is_strip(label);
    if let Some(page) = shown.pages.at(label, path) {
        let policy = if is_strip { STRIP_POLICY } else { PAGE_POLICY };
        return found_under(page.into_bytes(), HTML, policy);
    }
    if is_strip && path == SCRIPT_PATH {
        let script = SCRIPT.as_bytes().to_vec();
        return found_under(script, content_type(Path::new(path)), POLICY);
    }
    // Only a path the theme's assets name matches, so none leaves its folder, however long.
    let asked = shown.assets.as_ref().and_then(|(assets, files)| {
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
    let mut response = found_under(body, content_type(Path::new(file.as_str())), POLICY);
    // Pages of other origins load fonts, so these alone are served to any origin.
    if assets.fonts.iter().any(|font| &font.file == file) {
        let anyone = HeaderValue::from_static("*");
        let headers = response.headers_mut();
        headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, anyone);
    }
    response
}

/// `body` found, of `content_type`, under the content security policy `policy`.
fn found_under(body: Vec<u8>, content_type: &'static str, policy: &'static str) -> Served {
    let mut response = found(body, content_type);
    let policy = HeaderValue::from_static(policy);
    response
        .headers_mut()
        .insert(header::CONTENT_SECURITY_POLICY, policy);
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::approval_page;
    use crate::own_pages::about_text;
    use qordia_core::ApprovalId;
    use qordia_core::fakes::SequentialIdGen;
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

    /// What the scheme serves with `assets`, and the default theme's pages.
    fn with_assets(assets: Option<(Assets, ThemeFiles)>) -> Shown {
        let theme = ThemeStack::plain(default_theme().unwrap());
        let pages = Arc::new(own_pages(&theme, "Test Desk", "1.2.3"));
        pages.set_text(&about_text(
            "en",
            "About Qordia",
            ["Desk", "Runtime", "Theme"],
        ));
        Shown { pages, assets }
    }

    fn header(response: &Served, name: header::HeaderName) -> Option<&str> {
        response.headers().get(name).and_then(|v| v.to_str().ok())
    }

    #[test]
    fn only_the_themes_assets_are_served_and_nothing_in_them_runs() {
        let shown = with_assets(Some(served()));
        let get = |path: &str| serve(&shown, "app", &Method::GET, path);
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
        let post = serve(&shown, "app", &Method::POST, "/assets/logo.svg");
        assert_eq!(post.status(), StatusCode::METHOD_NOT_ALLOWED);
        let none = serve(&with_assets(None), "app", &Method::GET, "/assets/logo.svg");
        assert_eq!(none.status(), StatusCode::NOT_FOUND, "no theme's files");
    }

    #[test]
    fn an_asset_that_cannot_be_read_is_not_found_and_one_too_large_is_refused() {
        let (mut assets, _) = served();
        assets.splash = Some(ThemeFile::parse("assets/huge.png").unwrap());
        let mut files = MemoryTheme::default();
        let huge = vec![0; qordia_core::Limit::ThemeAssetBytes.max() + 1];
        files.insert("assets/huge.png", huge);
        let shown = with_assets(Some((assets, ThemeFiles::new(files))));
        let get = |path: &str| serve(&shown, "app", &Method::GET, path).status();
        assert_eq!(get("/assets/huge.png"), StatusCode::PAYLOAD_TOO_LARGE);
        assert_eq!(get("/assets/logo.svg"), StatusCode::NOT_FOUND);
    }

    #[test]
    fn a_theme_files_address_is_on_the_themes_scheme_and_serves_it_however_long() {
        let url = theme_file_url("assets/acme sans#1.woff2").unwrap();
        let origin = scheme_origin(THEME_SCHEME);
        assert_eq!(url, format!("{origin}/assets/acme%20sans%231.woff2"));
        let file = ThemeFile::parse("assets/acme sans#1.woff2").unwrap();
        let path = theme_file_path(&file).unwrap();
        assert_eq!(
            path, "/assets/acme%20sans%231.woff2",
            "for pages on the scheme"
        );

        let name = "フ".repeat(300);
        let long = format!("assets/{name}.woff2");
        assert!(long.len() > 900 && ThemeFile::parse(&long).is_ok());
        let (mut assets, _) = served();
        assets.splash = Some(ThemeFile::parse(&long).unwrap());
        let mut files = MemoryTheme::default();
        files.insert(long.clone(), b"long".to_vec());
        let shown = with_assets(Some((assets, ThemeFiles::new(files))));
        let url = Url::parse(&theme_file_url(&long).unwrap()).unwrap();
        let response = serve(&shown, "app", &Method::GET, url.path());
        assert_eq!(response.body().as_ref(), b"long");
    }

    #[test]
    fn an_approvals_page_is_for_its_own_window_while_it_waits() {
        let shown = with_assets(None);
        let ids = SequentialIdGen::new();
        let [id, other] = [ApprovalId::generate(&ids), ApprovalId::generate(&ids)];
        for id in [&id, &other] {
            shown.pages.ask(id, &approval_page::tests::text(true));
        }
        let get = |label: &str, path: &str| serve(&shown, label, &Method::GET, path).status();
        let (its, page) = (approval_page::label(&id), approval_page::path(&id));
        assert_eq!(get(&its, &page), StatusCode::OK);
        for label in ["about", "app:chart:1", &approval_page::label(&other)] {
            assert_eq!(get(label, &page), StatusCode::NOT_FOUND, "{label}");
        }
        for path in [
            "/about",
            &format!("{page}/once"),
            &approval_page::path(&other),
        ] {
            assert_eq!(get(&its, path), StatusCode::NOT_FOUND, "{path}");
        }
        shown.pages.forget_approval(&id);
        assert_eq!(get(&its, &page), StatusCode::NOT_FOUND, "it was answered");
    }

    #[test]
    fn a_strips_page_and_its_script_are_for_the_windows_of_strips() {
        let shown = with_assets(None);
        let get = |label: &str, path: &str| serve(&shown, label, &Method::GET, path);
        let (page, script) = (get("strip:1", "/strip"), get("strip:1", "/strip.js"));
        let policy = header(&page, header::CONTENT_SECURITY_POLICY).unwrap();
        assert!(
            policy.starts_with("default-src 'none'; script-src 'self';"),
            "{policy}"
        );
        assert_eq!(
            header(&script, header::CONTENT_TYPE),
            Some("text/javascript; charset=utf-8")
        );
        for label in ["about", "app:chart:1", "module:dock:1"] {
            for path in ["/strip", "/strip.js"] {
                assert_eq!(
                    get(label, path).status(),
                    StatusCode::NOT_FOUND,
                    "{label}{path}"
                );
            }
        }
        assert_eq!(get("strip:1", "/about").status(), StatusCode::NOT_FOUND);
    }

    #[test]
    fn the_desks_pages_are_served_with_no_script_and_only_the_themes_images_and_fonts() {
        let shown = with_assets(None);
        for path in ["/splash", "/about"] {
            let page = serve(&shown, "app", &Method::GET, path);
            assert_eq!(page.status(), StatusCode::OK, "{path}");
            assert!(page.body().starts_with(b"<!doctype html>"), "{path}");
            assert_eq!(header(&page, header::CONTENT_TYPE), Some(HTML));
            let policy = header(&page, header::CONTENT_SECURITY_POLICY).unwrap();
            let no_script = policy.starts_with("default-src 'none';") && !policy.contains("script");
            assert!(no_script, "nothing but what it names loads: {policy}");
            assert!(policy.contains("frame-ancestors 'none'"), "{policy}");
            assert_eq!(header(&page, header::ACCESS_CONTROL_ALLOW_ORIGIN), None);
            let post = serve(&shown, "app", &Method::POST, path);
            assert_eq!(post.status(), StatusCode::METHOD_NOT_ALLOWED);
        }
        assert_eq!(
            serve(&shown, "app", &Method::GET, "/splash/").status(),
            StatusCode::NOT_FOUND
        );
    }
}
