//! The desk's own pages, in its theme: the splash, the About page, those in place of apps that failed
//! too often, and the strips of tabs. None has a script but a strip's (`strip_page`), so no other can
//! call the desk. Each takes the theme as a stylesheet, which follows the mode the desk's windows are
//! in, and the theme's fonts and images from the theme's scheme, where they are served.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

use qordia_core::{ApprovalId, InstanceId, lock};
use qordia_theme::{Assets, ThemeStack, css_string, stylesheet};
use qordia_windows::{ApprovalText, DeskText, StoppedText};
use url::Url;

use crate::about_page::{self, About, NOTICES};
use crate::approval_page;
use crate::brand::{ABOUT, SPLASH};
use crate::bundle::html_escaped;
use crate::scheme_origin;
use crate::strip_page;
use crate::theme::{THEME_SCHEME, theme_file_path};

/// Where the pages in place of apps are on the theme's scheme, each under its window's instance.
const STOPPED: &str = "stopped/";

/// The desk's own pages: the splash, made once as the desk starts, the About page, made again in
/// each locale the runtime gives the desk's text in, one for each window whose app stopped, and one
/// for each approval that waits.
#[derive(Debug)]
pub(crate) struct OwnPages {
    splash: String,
    /// That of every strip.
    strip: String,
    /// The style of the others.
    style: String,
    /// The About page's heading, and the values of its rows, in any locale.
    heading: String,
    values: [String; 3],
    /// The file with the licences of what the runtime holds, which a release has.
    notices: Option<PathBuf>,
    /// The About page, once the runtime gives the desk's text. Held only to read or write it.
    about: Mutex<Option<About>>,
    /// The documents in place of apps, by the window they are in. Held only to read or write it.
    stopped: Mutex<BTreeMap<InstanceId, String>>,
    /// The documents of the approvals that wait. Held only to read or write it.
    approvals: Mutex<BTreeMap<ApprovalId, String>>,
}

impl OwnPages {
    /// With a page of the licences in the file `notices`, if there is one.
    pub(crate) fn with_notices(mut self, notices: Option<PathBuf>) -> Self {
        self.notices = notices;
        self
    }

    /// The page at `path` on the theme's scheme, if one is there for the webview labelled `label`:
    /// that of an approval is for its own window alone, and a strip's for those of strips.
    pub(crate) fn at(&self, label: &str, path: &str) -> Option<String> {
        if let Some(id) = approval_page::approval_of(label) {
            let its = path == approval_page::path(&id);
            return lock(&self.approvals).get(&id).filter(|_| its).cloned();
        }
        if strip_page::is_strip(label) {
            return (path == strip_page::PATH).then(|| self.strip.clone());
        }
        match path.strip_prefix('/') {
            Some(SPLASH) => Some(self.splash.clone()),
            Some(ABOUT) => lock(&self.about).as_ref().map(|about| about.page.clone()),
            Some(NOTICES) => self.notices(),
            Some(other) => {
                let instance = InstanceId::parse(other.strip_prefix(STOPPED)?).ok()?;
                lock(&self.stopped).get(&instance).cloned()
            }
            None => None,
        }
    }

    /// The About page's title, once the runtime gives the desk's text.
    pub(crate) fn about(&self) -> Option<String> {
        let about = lock(&self.about);
        about.as_ref().map(|about| about.title.clone())
    }

    /// The page of the licences, on a desk with an About page to come from.
    fn notices(&self) -> Option<String> {
        let About { lang, title, .. } = lock(&self.about).clone()?;
        let body = about_page::notices(self.notices.as_ref()?, &title)?;
        Some(document(&lang, &html_escaped(&title), &self.style, &body))
    }

    /// Makes the page for the window of `instance` that says its app stopped, in the words of
    /// `text`, with a link to `app`, the app's own. Returns its address.
    pub(crate) fn stopped(&self, instance: &InstanceId, text: &StoppedText, app: &Url) -> String {
        let [title, why, again] = [&text.title, &text.why, &text.again].map(|t| html_escaped(t));
        let app = html_escaped(app.as_str());
        let body =
            format!("<h1>{title}</h1><p>{why}</p><a class=\"again\" href=\"{app}\">{again}</a>");
        let page = document(&text.lang, &title, &self.style, &body);
        lock(&self.stopped).insert(instance.clone(), page);
        format!("{}{instance}", stopped_pages())
    }

    /// Makes the page of the approval `id`, which says `text`.
    pub(crate) fn ask(&self, id: &ApprovalId, text: &ApprovalText) {
        let title = html_escaped(&text.title);
        let body = approval_page::body(id, text);
        let page = document(&text.lang, &title, &self.style, &body);
        lock(&self.approvals).insert(id.clone(), page);
    }

    /// Whether the approval `id` still has a page.
    pub(crate) fn asks(&self, id: &ApprovalId) -> bool {
        lock(&self.approvals).contains_key(id)
    }

    /// The approval `id` waits no more, so its page goes.
    pub(crate) fn forget_approval(&self, id: &ApprovalId) {
        lock(&self.approvals).remove(id);
    }

    /// The window of `instance` is gone, and its page with it.
    pub(crate) fn forget_stopped(&self, instance: &InstanceId) {
        lock(&self.stopped).remove(instance);
    }

    /// Makes the About page again with `text`, with none when the runtime gives it no title.
    pub(crate) fn set_text(&self, text: &DeskText) {
        let about = text.about.as_ref().map(|title| {
            let notices = self.notices.is_some();
            let body = about_page::body(text, &self.heading, &self.values, notices);
            About {
                lang: text.lang.clone(),
                title: title.clone(),
                page: document(&text.lang, &html_escaped(title), &self.style, &body),
            }
        });
        *lock(&self.about) = about;
    }
}

/// What the address of every page in place of an app starts with.
fn stopped_pages() -> String {
    format!("{}/{STOPPED}", scheme_origin(THEME_SCHEME))
}

/// Whether the page at `url` says that an app stopped.
pub(crate) fn says_stopped(url: &Url) -> bool {
    url.as_str().starts_with(&stopped_pages())
}

/// How the pages lay out the theme's tokens.
const LAYOUT: &str = "html{height:100%}\
body{margin:0;min-height:100%;display:grid;place-items:center;background:var(--q-color-surface);\
color:var(--q-color-text);font-family:var(--q-font-family-body);\
font-size:var(--q-font-size-md);line-height:var(--q-font-line-height)}\
main{display:grid;justify-items:center;gap:var(--q-space-md);padding:var(--q-space-xl)}\
h1,p{margin:0;text-align:center}\
h1{font-size:var(--q-font-size-lg);font-weight:var(--q-font-weight-strong)}\
p{color:var(--q-color-text-muted)}\
.again{padding:var(--q-space-sm) var(--q-space-lg);border-radius:var(--q-radius-md);\
background:var(--q-color-accent);color:var(--q-color-text-on-accent);text-decoration:none}\
.again:focus-visible{outline:2px solid var(--q-color-focus);outline-offset:2px}\
.logo{max-width:12rem;max-height:6rem}\
.art{position:fixed;inset:0;width:100%;height:100%;object-fit:cover}";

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
        strip: document("en", &product, &style, &strip_page::body()),
        values: [
            desk.to_owned(),
            format!("Qordia {version}"),
            format!("{} {}", about.name(), about.version()),
        ],
        style,
        heading,
        notices: None,
        about: Mutex::default(),
        stopped: Mutex::default(),
        approvals: Mutex::default(),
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
    let (approvals, about) = (approval_page::LAYOUT, about_page::LAYOUT);
    let (tokens, strip) = (tokens.unwrap_or_default(), strip_page::LAYOUT);
    format!("{tokens}{faces}{LAYOUT}{approvals}{about}{strip}")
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
mod tests;
