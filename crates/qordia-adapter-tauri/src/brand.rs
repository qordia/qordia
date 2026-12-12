//! The desk's own pages, in its theme: the splash it shows while it starts, and its About page.
//! Neither has a script, so neither can call the desk. Each takes the theme as a stylesheet, which
//! follows the mode the desk's windows are in, and the theme's fonts and images from the theme's
//! scheme, where they are served.

use core::fmt::Write as _;
use core::sync::atomic::{AtomicBool, Ordering};

use qordia_theme::{Assets, ThemeStack, css_string, stylesheet};
use tauri::{AppHandle, Manager, Runtime, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::bundle::html_escaped;
use crate::environment::{OwnPage, build_window, raise_page};
use crate::scheme_url;
use crate::theme::{THEME_SCHEME, theme_file_path};

/// The splash's window label, and its path on the theme's scheme.
pub(crate) const SPLASH: &str = "splash";
/// The About page's window label, and its path on the theme's scheme.
pub(crate) const ABOUT: &str = "about";

/// The desk's own pages, made once as it starts.
#[derive(Debug)]
pub(crate) struct OwnPages {
    splash: String,
    about: String,
}

impl OwnPages {
    /// The page at `path` on the theme's scheme, if one is there.
    pub(crate) fn at(&self, path: &str) -> Option<&str> {
        match path.strip_prefix('/') {
            Some(SPLASH) => Some(&self.splash),
            Some(ABOUT) => Some(&self.about),
            _ => None,
        }
    }
}

/// What the desk's windows of its pages need: the name its theme gives the runtime, and whether
/// the splash is still wanted, as its window takes a while to build.
#[derive(Debug)]
pub(crate) struct Brand {
    product: String,
    splash_wanted: AtomicBool,
}

impl Brand {
    pub(crate) fn new(theme: &ThemeStack) -> Self {
        Self {
            product: theme.package().product().to_owned(),
            splash_wanted: AtomicBool::new(false),
        }
    }

    /// The title of the About page's window and of the tray's item that opens it.
    pub(crate) fn about(&self) -> String {
        about(&self.product)
    }
}

/// The title of the About page of `product`.
fn about(product: &str) -> String {
    format!("About {product}")
}

/// How the pages lay out the theme's tokens.
const LAYOUT: &str = "html,body{margin:0;height:100%;overflow:hidden}\
body{display:grid;place-items:center;background:var(--q-color-surface);\
color:var(--q-color-text);font-family:var(--q-font-family-body);\
font-size:var(--q-font-size-md);line-height:var(--q-font-line-height)}\
main{display:grid;justify-items:center;gap:var(--q-space-md);padding:var(--q-space-xl)}\
h1{margin:0;font-size:var(--q-font-size-lg);font-weight:var(--q-font-weight-strong)}\
.logo{max-width:12rem;max-height:6rem}\
.art{position:fixed;inset:0;width:100%;height:100%;object-fit:cover}\
dl{display:grid;grid-template-columns:auto auto;gap:var(--q-space-xs) var(--q-space-md);margin:0}\
dt{color:var(--q-color-text-muted)}dd{margin:0}";

/// The pages of the desk named `desk`, on the runtime at `version`, in `theme`. The splash shows
/// the theme's splash image, else its logo and product name; the About page its logo, product
/// name, the desk, the runtime and the theme.
pub(crate) fn own_pages(theme: &ThemeStack, desk: &str, version: &str) -> OwnPages {
    let package = theme.package();
    let assets = package.assets();
    let product = html_escaped(package.product());
    let logo = logo(assets, &product);
    let heading = format!("{logo}<h1>{product}</h1>");
    let splash = match assets.splash.as_ref().and_then(theme_file_path) {
        Some(art) => format!(
            "<img class=\"art\" src=\"{}\" alt=\"{product}\">",
            html_escaped(&art)
        ),
        None => heading.clone(),
    };
    let mut rows = String::new();
    for (term, value) in [
        ("Desk", desk.to_owned()),
        ("Runtime", format!("Qordia {version}")),
        (
            "Theme",
            format!("{} {}", package.about().name(), package.about().version()),
        ),
    ] {
        let _written = write!(rows, "<dt>{term}</dt><dd>{}</dd>", html_escaped(&value));
    }
    let style = style(theme);
    OwnPages {
        splash: document(&product, &style, &splash),
        about: document(
            &about(&product),
            &style,
            &format!("{heading}<dl>{rows}</dl>"),
        ),
    }
}

fn document(title: &str, style: &str, body: &str) -> String {
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<meta charset=\"utf-8\">\n<title>{title}</title>\n\
         <style>{style}</style>\n<main>{body}</main>\n"
    )
}

/// The theme's tokens, its fonts under the families its tokens name, and the pages' layout.
fn style(theme: &ThemeStack) -> String {
    let tokens = stylesheet(&theme.layers());
    let tokens =
        tokens.inspect_err(|error| tracing::warn!(%error, "the desk's pages show no theme"));
    let faces = theme.faces().into_iter().filter_map(|face| {
        let font = face.font;
        let style = if font.italic { "italic" } else { "normal" };
        Some(format!(
            "@font-face{{font-family:{};src:url({});font-weight:{};font-style:{style}}}",
            css_string(&font.family),
            css_string(&theme_file_path(&font.file)?),
            font.weight,
        ))
    });
    let faces: String = faces.collect();
    format!("{}{faces}{LAYOUT}", tokens.unwrap_or_default())
}

/// The theme's logo, its dark one on dark and high-contrast pages, or nothing.
fn logo(assets: &Assets, alt: &str) -> String {
    let light = assets.logo.as_ref().and_then(theme_file_path);
    let dark = assets.logo_dark.as_ref().and_then(theme_file_path);
    let Some(shown) = light.or_else(|| dark.clone()) else {
        return String::new();
    };
    let dark = dark.map_or_else(String::new, |dark| {
        let media = "(prefers-color-scheme: dark), (forced-colors: active)";
        format!(
            "<source srcset=\"{}\" media=\"{media}\">",
            html_escaped(&dark)
        )
    });
    let shown = html_escaped(&shown);
    format!("<picture>{dark}<img class=\"logo\" src=\"{shown}\" alt=\"{alt}\"></picture>")
}

/// The address of the page `label` names on the theme's scheme.
fn page_url(label: &str) -> Option<WebviewUrl> {
    let url = scheme_url(THEME_SCHEME, &format!("/{label}")).ok()?;
    Some(WebviewUrl::CustomProtocol(url))
}

/// Opens the About page, or brings it to the front.
pub(crate) fn show_about<R: Runtime>(app: &AppHandle<R>) {
    let (Some(brand), Some(url)) = (app.try_state::<Brand>(), page_url(ABOUT)) else {
        return;
    };
    let page = OwnPage {
        label: ABOUT,
        url,
        title: brand.about(),
        size: (400.0, 320.0),
    };
    raise_page(app, page);
}

/// Shows the splash, or closes it. Its window is built on a worker, which may wait for the event
/// loop to start: it builds none if the splash is no longer wanted by then, and closes the one it
/// built if it is no longer wanted once built.
pub(crate) fn show_splash<R: Runtime>(app: &AppHandle<R>, shown: bool) {
    let Some(brand) = app.try_state::<Brand>() else {
        return;
    };
    brand.splash_wanted.store(shown, Ordering::Relaxed);
    let window = app.get_webview_window(SPLASH);
    if !shown {
        if let Some(window) = window {
            close(&window);
        }
        return;
    }
    let Some(url) = page_url(SPLASH).filter(|_| window.is_none()) else {
        return;
    };
    let (app, title) = (app.clone(), brand.product.clone());
    tauri::async_runtime::spawn_blocking(move || {
        if !splash_wanted(&app) {
            return;
        }
        let builder = WebviewWindowBuilder::new(&app, SPLASH, url)
            .title(title)
            .inner_size(480.0, 300.0)
            .center()
            .decorations(false)
            .resizable(false)
            .skip_taskbar(true);
        match build_window(builder, &app) {
            Ok(window) if !splash_wanted(&app) => close(&window),
            Ok(_) => {}
            Err(error) => tracing::warn!(%error, "cannot show the splash"),
        }
    });
}

fn splash_wanted<R: Runtime>(app: &AppHandle<R>) -> bool {
    let brand = app.try_state::<Brand>();
    brand.is_some_and(|brand| brand.splash_wanted.load(Ordering::Relaxed))
}

fn close<R: Runtime>(window: &WebviewWindow<R>) {
    if let Err(error) = window.close() {
        tracing::warn!(label = window.label(), %error, "cannot close a window");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qordia_theme::default_theme;
    use qordia_theme::fakes::{default_with, stacked};
    use serde_json::json;

    /// A theme of Acme's, with a product name that tries to end the page's style and title.
    fn acme() -> ThemeStack {
        let mut files = default_with(|manifest| {
            manifest["id"] = json!("acme.brand");
            manifest["productName"] = json!("Acme </style></title><script>x()</script>");
            manifest["assets"] = json!({
                "logo": "assets/logo.svg",
                "logoDark": "assets/logo dark.svg",
                "splash": "assets/splash.png",
                "fonts": [{ "family": "Acme Sans", "src": "assets/acme sans.woff2" }]
            });
        });
        for asset in ["logo.svg", "logo dark.svg", "splash.png", "acme sans.woff2"] {
            files.insert(format!("assets/{asset}"), b"x".to_vec());
        }
        stacked(files).unwrap()
    }

    #[test]
    fn a_themes_pages_show_its_brand_and_nothing_in_them_can_end_where_it_is() {
        let pages = own_pages(&acme(), "Desk \"<b>\"", "1.2.3");
        for page in [&pages.splash, &pages.about] {
            assert!(!page.contains("<script") && !page.contains("<b>"), "{page}");
            assert_eq!(page.matches("</style>").count(), 1, "{page}");
            assert_eq!(page.matches("</title>").count(), 1, "{page}");
            let face = "@font-face{font-family:\"Acme Sans\";src:url(\"/assets/acme%20sans.woff2\");\
                        font-weight:400;font-style:normal}";
            assert!(page.contains(face), "{page}");
        }
        let art = "<img class=\"art\" src=\"/assets/splash.png\"";
        assert!(pages.splash.contains(art), "{}", pages.splash);
        let logo = "<picture><source srcset=\"/assets/logo%20dark.svg\" media=\"(prefers-color-scheme: \
                    dark), (forced-colors: active)\"><img class=\"logo\" src=\"/assets/logo.svg\"";
        assert!(pages.about.contains(logo), "{}", pages.about);
        for row in ["<dd>Desk &quot;&lt;b>&quot;</dd>", "<dd>Qordia 1.2.3</dd>"] {
            assert!(pages.about.contains(row), "{row} in {}", pages.about);
        }
        assert_eq!(pages.at("/about"), Some(pages.about.as_str()));
        assert_eq!(pages.at("/splash"), Some(pages.splash.as_str()));
        assert_eq!(pages.at("/assets/logo.svg"), None);
    }

    #[test]
    fn the_default_themes_pages_show_the_runtimes_name_in_its_tokens() {
        let theme = ThemeStack::plain(default_theme().unwrap());
        let pages = own_pages(&theme, "Test Desk", "1.2.3");
        assert!(
            pages.splash.contains("<main><h1>Qordia</h1></main>"),
            "{}",
            pages.splash
        );
        assert!(
            pages.about.contains("<title>About Qordia</title>"),
            "{}",
            pages.about
        );
        for page in [&pages.splash, &pages.about] {
            assert!(
                page.contains("@layer qordia.defaults"),
                "the theme's tokens"
            );
            assert!(
                !page.contains("@font-face") && !page.contains("<img"),
                "{page}"
            );
        }
        assert_eq!(Brand::new(&theme).about(), "About Qordia");
    }
}
