//! Routes: where in an app a window of it opens.

use qordia_core::Limit;
use url::Position;

use crate::source::{AppSource, app_source};

/// Why no window of an app opens at a route.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RouteRefusal {
    /// It is longer than [`Limit::RouteBytes`].
    #[error("a `route` has at most {} bytes", Limit::RouteBytes.max())]
    TooLong,
    /// It is not a URL, or one with another scheme, user, host or port.
    #[error("a `route` stays on the scheme, host and port that its app loads from")]
    Elsewhere,
    /// It is of another page than the one that a bundle has.
    #[error("an app from the desk's folder has one page, so its `route` begins with `?` or `#`")]
    OtherPage,
}

impl AppSource {
    /// The app at `route`, which is as a link on its first page would have it: `/orders/5`,
    /// `?view=orders` or `#/orders`. An app outside the desk has no pages, and is as it was.
    ///
    /// # Errors
    ///
    /// [`RouteRefusal`] for a route that is too long or leaves the app.
    pub fn at(&self, route: &str) -> Result<Self, RouteRefusal> {
        let length = Limit::RouteBytes.check(route.len());
        length.map_err(|_| RouteRefusal::TooLong)?;
        let (page, kept, refusal) = match self {
            Self::Remote(url) => (
                Ok(url.clone()),
                Position::BeforePath,
                RouteRefusal::Elsewhere,
            ),
            Self::Bundle { root, entry } => {
                let page = root.join(&format!(".{entry}"));
                (page, Position::AfterPath, RouteRefusal::OtherPage)
            }
            Self::Bridge | Self::Native(_) => return Ok(self.clone()),
        };
        let page = page.map_err(|_| refusal)?;
        let url = page.join(route).map_err(|_| refusal)?;
        // Not by `origin`, which a `blob:` URL has of the page that made it.
        if url[..kept] == page[..kept] {
            Ok(app_source(url))
        } else {
            Err(refusal)
        }
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::location::testing::local;

    fn app(url: &str) -> AppSource {
        app_source(local().resolve(url, "p").unwrap())
    }

    fn remote() -> AppSource {
        app("https://orders.acme.example/desk/?mode=dark#top")
    }

    /// Where `app` is at `route`: its URL, or a bundle's entry.
    fn at(app: &AppSource, route: &str) -> Result<String, RouteRefusal> {
        Ok(match app.at(route)? {
            AppSource::Remote(url) => url.into(),
            AppSource::Bundle { entry, .. } => entry,
            AppSource::Bridge | AppSource::Native(_) => String::new(),
        })
    }

    #[test]
    fn a_route_is_a_link_on_the_first_page() {
        for (route, expected) in [
            ("/orders/5", "https://orders.acme.example/orders/5"),
            ("orders", "https://orders.acme.example/desk/orders"),
            ("?view=a", "https://orders.acme.example/desk/?view=a"),
            ("#/b", "https://orders.acme.example/desk/?mode=dark#/b"),
            (
                "https://orders.acme.example:443/x",
                "https://orders.acme.example/x",
            ),
        ] {
            assert_eq!(at(&remote(), route).as_deref(), Ok(expected));
        }
    }

    #[test]
    fn no_route_leaves_the_app() {
        for route in [
            "//evil.example/",
            r"\\evil.example/",
            r"/\evil.example/",
            r"https:\\evil.example",
            "/\t/evil.example/",
            " https://evil.example/",
            "//user@orders.acme.example/",
            "//orders.acme.example:8443/",
            "http://orders.acme.example/",
            "blob:https://orders.acme.example/5",
            "data:text/html,x",
            "javascript:alert(1)",
            "file:///C:/desk/x.html",
        ] {
            let refused = Err(RouteRefusal::Elsewhere);
            assert_eq!(at(&remote(), route), refused, "{route}");
        }
    }

    #[test]
    fn a_bundle_has_one_page() {
        let bundle = app("apps/orders/index.html?mode=dark#top");
        for (route, expected) in [
            ("?view=a", "/index.html?view=a"),
            ("#/b", "/index.html?mode=dark#/b"),
            ("", "/index.html?mode=dark"),
        ] {
            assert_eq!(at(&bundle, route).as_deref(), Ok(expected));
        }
        assert_eq!(at(&app("apps/orders/"), "#/b").as_deref(), Ok("/#/b"));
        for route in ["/orders", "other.html", "../news/index.html", "//host/x"] {
            let refused = Err(RouteRefusal::OtherPage);
            assert_eq!(at(&bundle, route), refused, "{route}");
        }
    }

    #[test]
    fn a_route_has_a_longest_length() {
        let longest = format!("#{}", "x".repeat(Limit::RouteBytes.max() - 1));
        assert!(remote().at(&longest).is_ok());
        let refused = remote().at(&format!("{longest}x"));
        assert_eq!(refused, Err(RouteRefusal::TooLong));
    }

    proptest! {
        /// Whatever the route, the app stays where it loads from.
        #[test]
        fn an_app_at_a_route_is_the_same_app(parts in proptest::collection::vec(prop_oneof![
            Just("/"), Just(r"\"), Just("\t"), Just(":"), Just("@"), Just("?"), Just("#"), Just(".."),
            Just("https"), Just("blob"), Just("file"), Just("evil.example"), Just("orders.acme.example"),
        ], 0..8)) {
            let route = parts.concat();
            if let Ok(AppSource::Remote(url)) = remote().at(&route) {
                prop_assert!(url.as_str().starts_with("https://orders.acme.example/"), "{url}");
            }
            let bundle = app("apps/orders/index.html");
            if let Ok(AppSource::Bundle { root, entry }) = bundle.at(&route) {
                prop_assert_eq!(root.as_str(), "file:///C:/desk/apps/orders/");
                prop_assert_eq!(entry.split(['?', '#']).next(), Some("/index.html"));
            }
        }
    }
}
