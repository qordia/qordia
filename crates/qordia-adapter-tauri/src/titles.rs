//! The titles of the pages of windows that take them.

use std::sync::Arc;

use qordia_windows::{PageTitle, WindowSpec};
use tauri::{AppHandle, Manager, Runtime, WebviewWindowBuilder};
use url::Url;

use crate::reports::{News, Reports};
use crate::webview::{is_at, origin};

/// Has the window of `spec`, which `builder` makes, report each title of its pages.
pub(crate) fn followed<'a, R: Runtime>(
    builder: WebviewWindowBuilder<'a, R, AppHandle<R>>,
    spec: &WindowSpec,
) -> WebviewWindowBuilder<'a, R, AppHandle<R>> {
    let (instance, home) = (spec.instance.clone(), origin(spec));
    builder.on_document_title_changed(move |window, title| {
        // Asked now, as the window may be on another page once its news is looked at.
        let url = window.url().ok();
        let is_own = url.is_some_and(|url| is_at(&home, &url) && !is_address(&title, &url));
        let news = News::Titled(is_own.then_some(PageTitle(title)));
        window.state::<Arc<Reports>>().add(instance.clone(), news);
    })
}

/// Whether `title` is only the address of the page at `url`, as `WebView2` has it for a page without one: with
/// no `http://`, and as people read it.
fn is_address(title: &str, url: &Url) -> bool {
    let address = if title.contains("://") {
        url.join(title)
    } else {
        url.join(&format!("//{title}"))
    };
    address.is_ok_and(|address| address == *url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_of_a_page_is_no_title() {
        let is_address = |title, url| is_address(title, &Url::parse(url).unwrap());
        for (title, url) in [
            ("localhost:5173/desk", "http://localhost:5173/desk"),
            ("crm", "http://crm/"),
            (
                "https://acme.example/a?b=1#c",
                "https://acme.example/a?b=1#c",
            ),
            (
                "bücher.example/a?z=\"%27<>#ü b",
                "http://xn--bcher-kva.example/a?z=%22%27%3C%3E#%C3%BC%20b",
            ),
        ] {
            assert!(is_address(title, url), "{title}");
        }
        for (title, url) in [
            ("Open orders", "https://acme.example/"),
            ("", "https://acme.example/"),
            ("acme.example is down", "https://acme.example/"),
            ("crm/today", "https://crm/"),
        ] {
            assert!(!is_address(title, url), "{title}");
        }
    }
}
