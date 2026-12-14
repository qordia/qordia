//! The desk's own pages, in its theme: the splash it shows while it starts, and its About page.
//! Neither has a script, so neither can call the desk. Each takes the theme as a stylesheet, which
//! follows the mode the desk's windows are in, and the theme's fonts and images from the theme's
//! scheme, where they are served.

use core::fmt::Write as _;
use core::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use qordia_core::lock;
use qordia_theme::{Assets, ThemeStack, css_string, stylesheet};
use qordia_windows::DeskText;
use tauri::{AppHandle, Manager, Runtime, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::bundle::html_escaped;
use crate::environment::{OwnPage, Profile, build_window, raise_page};
use crate::scheme_url;
use crate::theme::{THEME_SCHEME, theme_file_path};

/// The splash's window label, and its path on the theme's scheme.
pub(crate) const SPLASH: &str = "splash";
/// The About page's window label, and its path on the theme's scheme.
pub(crate) const ABOUT: &str = "about";

/// The desk's own pages: the splash, made once as the desk starts, and the About page, made
/// again in each locale the runtime gives the desk's text in.
#[derive(Debug)]
pub(crate) struct OwnPages {
    splash: String,
    /// The About page's style, its heading, and the values of its rows, in any locale.
    style: String,
    heading: String,
    values: [String; 3],
    /// The About page's title and document, once the runtime gives the desk's text. Held only
    /// to read or write it.
    about: Mutex<Option<(String, String)>>,
}

impl OwnPages {
    /// The page at `path` on the theme's scheme, if one is there.
    pub(crate) fn at(&self, path: &str) -> Option<String> {
        match path.strip_prefix('/') {
            Some(SPLASH) => Some(self.splash.clone()),
            Some(ABOUT) => lock(&self.about).as_ref().map(|(_, page)| page.clone()),
            _ => None,
        }
    }

    /// Makes the About page again with `text`, with none when the runtime gives it no title.
    pub(crate) fn set_text(&self, text: &DeskText) {
        let about = text.about.as_ref().map(|title| {
            let mut rows = String::new();
            for (term, value) in text.about_labels.iter().zip(&self.values) {
                let (term, value) = (html_escaped(term), html_escaped(value));
                let _written = write!(rows, "<dt>{term}</dt><dd>{value}</dd>");
            }
            // The labels' own script sets which way the rows run.
            let body = format!("{}<dl dir=\"auto\">{rows}</dl>", self.heading);
            let page = document(&text.lang, &html_escaped(title), &self.style, &body);
            (title.clone(), page)
        });
        *lock(&self.about) = about;
    }
}

/// What the desk's windows of its pages need: the name its theme gives the runtime, whether the
/// splash is still wanted, as its window takes a while to build, and the pages themselves.
#[derive(Debug)]
pub(crate) struct Brand {
    product: String,
    splash_wanted: AtomicBool,
    pages: Arc<OwnPages>,
}

impl Brand {
    pub(crate) fn new(theme: &ThemeStack, pages: Arc<OwnPages>) -> Self {
        Self {
            product: theme.package().product().to_owned(),
            splash_wanted: AtomicBool::new(false),
            pages,
        }
    }

    /// The title of the About page's window and of the tray's item that opens it, once the
    /// runtime gives the desk's text.
    pub(crate) fn about(&self) -> Option<String> {
        lock(&self.pages.about)
            .as_ref()
            .map(|(title, _)| title.clone())
    }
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
/// the theme's splash image, else its logo and product name; the About page, once the runtime
/// gives the desk's text, its logo, product name, the desk, the runtime and the theme.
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
    let style = style(theme);
    let about = package.about();
    OwnPages {
        splash: document("en", &product, &style, &splash),
        values: [
            desk.to_owned(),
            format!("Qordia {version}"),
            format!("{} {}", about.name(), about.version()),
        ],
        style,
        heading,
        about: Mutex::default(),
    }
}

/// A page in `lang` titled `title`, with `style` and `body`, each already safe in HTML.
fn document(lang: &str, title: &str, style: &str, body: &str) -> String {
    let lang = html_escaped(lang);
    format!(
        "<!doctype html>\n<html lang=\"{lang}\">\n<meta charset=\"utf-8\">\n<title>{title}</title>\n\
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
    let Some(title) = brand.about() else {
        return;
    };
    let page = OwnPage {
        label: ABOUT,
        url,
        title,
        size: (400.0, 320.0),
    };
    raise_page(app, page);
}

/// Makes the About page of `app` again with `text`: an About window that is open shows it at
/// once, or closes when the desk has no About page now.
pub(crate) fn set_text<R: Runtime>(app: &AppHandle<R>, text: &DeskText) {
    let Some(brand) = app.try_state::<Brand>() else {
        return;
    };
    brand.pages.set_text(text);
    let Some(window) = app.get_webview_window(ABOUT) else {
        return;
    };
    let Some(title) = brand.about() else {
        return close(&window);
    };
    if let Err(error) = window.set_title(&title).and_then(|()| window.reload()) {
        tracing::warn!(%error, "cannot show the About page in the desk's new text");
    }
}

/// Shows the splash, or closes it. Its window is built on a worker, which may wait for the event
/// loop to start: it builds none if the splash is no longer wanted by then, and closes the one it
/// built if it is no longer wanted once built.
pub(crate) fn show_splash<R: Runtime>(app: &AppHandle<R>, shown: bool) {
    let Some(brand) = app.try_state::<Brand>() else {
        return;
    };
    // For `pnpm test:theme`, as a desk may open before its splash loads. Never in a release build.
    let kept = cfg!(debug_assertions) && std::env::var_os("QORDIA_TEST_SPLASH").is_some();
    brand.splash_wanted.store(shown || kept, Ordering::Relaxed);
    let window = app.get_webview_window(SPLASH);
    if !shown {
        if let Some(window) = window
            && !kept
        {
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
        match build_window(builder, &Profile::desk(), &app) {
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

/// What the runtime gives the About page in `lang`: its title `about`, and `labels`.
#[cfg(test)]
pub(crate) fn about_text(lang: &str, about: &str, labels: [&str; 3]) -> DeskText {
    DeskText {
        lang: lang.to_owned(),
        about: Some(about.to_owned()),
        about_labels: labels.map(str::to_owned),
        ..DeskText::default()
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
        assert_eq!(
            pages.at("/about"),
            None,
            "none before the runtime gives its text"
        );
        pages.set_text(&about_text(
            "en",
            "About </title><b>",
            ["Desk", "Runtime", "<b>"],
        ));
        let about = pages.at("/about").unwrap();
        for page in [&pages.splash, &about] {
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
        assert!(about.contains(logo), "{about}");
        for row in ["<dd>Desk &quot;&lt;b>&quot;</dd>", "<dd>Qordia 1.2.3</dd>"] {
            assert!(about.contains(row), "{row} in {about}");
        }
        assert_eq!(pages.at("/splash"), Some(pages.splash.clone()));
        assert_eq!(pages.at("/assets/logo.svg"), None);
    }

    #[test]
    fn the_about_page_is_made_again_in_each_locale_the_runtime_gives() {
        let theme = ThemeStack::plain(default_theme().unwrap());
        let brand = Brand::new(&theme, Arc::new(own_pages(&theme, "Test Desk", "1.2.3")));
        assert_eq!(brand.about(), None);
        brand.pages.set_text(&about_text(
            "ar",
            "حول Qordia",
            ["سطح المكتب", "وقت التشغيل", "السمة"],
        ));
        assert_eq!(brand.about().as_deref(), Some("حول Qordia"));
        let about = brand.pages.at("/about").unwrap();
        for part in [
            "<html lang=\"ar\">",
            "<title>حول Qordia</title>",
            "<dl dir=\"auto\"><dt>سطح المكتب</dt><dd>Test Desk</dd>",
            "<dt>السمة</dt><dd>Qordia ",
        ] {
            assert!(about.contains(part), "{part} in {about}");
        }
        brand.pages.set_text(&DeskText {
            about: None,
            ..about_text("en", "About Qordia", ["Desk", "Runtime", "Theme"])
        });
        assert_eq!((brand.about(), brand.pages.at("/about")), (None, None));
    }

    #[test]
    fn the_default_themes_pages_show_the_runtimes_name_in_its_tokens() {
        let theme = ThemeStack::plain(default_theme().unwrap());
        let pages = own_pages(&theme, "Test Desk", "1.2.3");
        pages.set_text(&about_text(
            "en",
            "About Qordia",
            ["Desk", "Runtime", "Theme"],
        ));
        let about = pages.at("/about").unwrap();
        assert!(
            pages.splash.contains("<main><h1>Qordia</h1></main>"),
            "{}",
            pages.splash
        );
        assert!(about.contains("<title>About Qordia</title>"), "{about}");
        for page in [&pages.splash, &about] {
            assert!(
                page.contains("@layer qordia.defaults"),
                "the theme's tokens"
            );
            assert!(
                !page.contains("@font-face") && !page.contains("<img"),
                "{page}"
            );
        }
    }
}
