//! The About page, and the page it links to: the licences of the packages of others in the runtime,
//! which a release has in a file.

use core::fmt::Write as _;
use std::path::Path;

use qordia_core::Limit;
use qordia_runtime::read_file;
use qordia_windows::DeskText;

use crate::brand::ABOUT;
use crate::bundle::html_escaped;

/// The path of the licences' page on the theme's scheme.
pub(crate) const NOTICES: &str = "notices";

/// How both pages lay out what they say.
pub(crate) const LAYOUT: &str = "dl{display:grid;grid-template-columns:auto auto;\
gap:var(--q-space-xs) var(--q-space-md);margin:0}\
dt{color:var(--q-color-text-muted)}dd{margin:0}\
.link{color:inherit}\
.link:focus-visible{outline:2px solid var(--q-color-focus);outline-offset:2px}\
pre{margin:0;font-size:var(--q-font-size-sm);white-space:pre-wrap;overflow-wrap:anywhere}";

/// The About page: its language, its title and its document.
#[derive(Clone, Debug)]
pub(crate) struct About {
    pub(crate) lang: String,
    pub(crate) title: String,
    pub(crate) page: String,
}

/// What the About page says in the words of `text`: `heading`, a row for each of `values`, and a
/// link to the licences if there are any to show.
pub(crate) fn body(text: &DeskText, heading: &str, values: &[String; 3], notices: bool) -> String {
    let mut rows = String::new();
    for (term, value) in text.about_labels.iter().zip(values) {
        let (term, value) = (html_escaped(term), html_escaped(value));
        let _written = write!(rows, "<dt>{term}</dt><dd>{value}</dd>");
    }
    let link = notices.then(|| link(NOTICES, &text.about_notices));
    let link = link.unwrap_or_default();
    // The labels' own script sets which way the rows run.
    format!("{heading}<dl dir=\"auto\">{rows}</dl>{link}")
}

/// What the licences' page says: the text of `file`, which is in English, after a link back to the
/// About page, titled `about`. Read each time, as it is large and few open it.
pub(crate) fn notices(file: &Path, about: &str) -> Option<String> {
    let text = read_file(file, Limit::BundleFileBytes.max())
        .inspect_err(|error| tracing::warn!(%error, "cannot read the runtime's licences"))
        .ok()?;
    let text = html_escaped(&String::from_utf8_lossy(&text));
    let back = link(ABOUT, about);
    Some(format!("{back}<pre lang=\"en\" dir=\"ltr\">{text}</pre>"))
}

fn link(page: &str, label: &str) -> String {
    let label = html_escaped(label);
    format!("<a class=\"link\" href=\"/{page}\">{label}</a>")
}

#[cfg(test)]
mod tests {
    use qordia_theme::{ThemeStack, default_theme};

    use super::*;
    use crate::own_pages::{about_text, own_pages};

    #[test]
    fn a_releases_about_page_links_to_its_licences_and_they_link_back() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("notices.txt");
        std::fs::write(&file, "serde <David> & \"others\"").unwrap();
        let theme = ThemeStack::plain(default_theme().unwrap());
        let text = DeskText {
            about_notices: "Mentions <légales>".to_owned(),
            ..about_text("fr", "À propos", ["Bureau", "Version", "Thème"])
        };

        let pages = own_pages(&theme, "Test Desk", "1.2.3").with_notices(Some(file.clone()));
        assert_eq!(pages.at("", "/notices"), None, "none before the About page");
        pages.set_text(&text);
        let about = pages.at("", "/about").unwrap();
        let link = "<a class=\"link\" href=\"/notices\">Mentions &lt;légales></a>";
        assert!(about.contains(link), "{about}");
        let notices = pages.at("", "/notices").unwrap();
        for part in [
            "<html lang=\"fr\">",
            "<a class=\"link\" href=\"/about\">À propos</a>",
            "<pre lang=\"en\" dir=\"ltr\">serde &lt;David> &amp; &quot;others&quot;</pre>",
        ] {
            assert!(notices.contains(part), "{part} in {notices}");
        }

        std::fs::remove_file(&file).unwrap();
        assert_eq!(pages.at("", "/notices"), None, "its file went");
        let built = own_pages(&theme, "Test Desk", "1.2.3");
        built.set_text(&text);
        assert_eq!(built.at("", "/notices"), None);
        assert!(!built.at("", "/about").unwrap().contains("/notices"));
    }
}
