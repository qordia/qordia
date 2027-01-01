//! Where each app comes from: a web app's address, a native app's program, or nowhere the desk knows of.

use qordia_types::manifest_v1::{self as record, AppType};
use url::Url;

use crate::error::{Issue, Issues};
use crate::location::Base;
use crate::native::{Native, native};

/// Where an app loads from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppSource {
    /// A network URL: https, or http on a loopback host.
    Remote(Url),
    /// A static bundle folder inside the manifest's folder, served by the runtime.
    Bundle {
        /// The folder, as a `file:` URL ending in `/`.
        root: Url,
        /// The entry page's path in the folder, with any query and fragment.
        entry: String,
    },
    /// Nowhere the desk knows of: an app of `type` `other`, which runs outside the desk and joins
    /// it over the local bridge. It has no window.
    Bridge,
    /// A program that the desk starts, which opens windows of its own.
    Native(Native),
}

impl AppSource {
    /// Whether it is a web app, which the desk opens in windows of its own.
    #[must_use]
    pub const fn is_web(&self) -> bool {
        matches!(self, Self::Remote(_) | Self::Bundle { .. })
    }

    /// Whether it is a program that the desk starts.
    #[must_use]
    pub const fn is_native(&self) -> bool {
        matches!(self, Self::Native(_))
    }

    /// Whether it only joins the desk, over its local bridge: nothing in the desk starts it.
    #[must_use]
    pub const fn joins(&self) -> bool {
        matches!(self, Self::Bridge)
    }

    /// Whether programs may join the desk as the app, over its local bridge.
    #[must_use]
    pub const fn may_join(&self) -> bool {
        match self {
            Self::Bridge => true,
            Self::Native(native) => native.speaks_fdc3(),
            Self::Remote(_) | Self::Bundle { .. } => false,
        }
    }
}

/// Where the app of `record` comes from. Its `details` must be those of its `type`.
pub(crate) fn source_of(
    record: &record::App,
    base: &Base,
    at: &impl Fn(&str) -> String,
    issues: &mut Issues,
) -> Option<AppSource> {
    let (path, problem, fix) = match (record.type_, &record.details.url) {
        (AppType::Web, Some(url)) => {
            let url = issues.keep(base.resolve(url, &at("details.url")))?;
            return Some(app_source(url));
        }
        (AppType::Other, None) => return Some(AppSource::Bridge),
        (AppType::Native, None) => return native(record, base, at, issues).map(AppSource::Native),
        (AppType::Web, None) => (
            "details",
            "a web app needs the `url` it loads from",
            "give `details.url`, or make it `\"type\": \"other\"` if it runs outside the desk",
        ),
        (AppType::Other, Some(_)) => (
            "details.url",
            "an app of `type` `other` runs outside the desk, so it has no `url`",
            "give it `\"details\": {}`, or make it `\"type\": \"web\"`",
        ),
        (AppType::Native, Some(_)) => (
            "details.url",
            "an app of `type` `native` is a program, so it has no `url`",
            "give the `path` of its program, or make it `\"type\": \"web\"`",
        ),
    };
    issues.push(Issue::new(at(path), problem, fix));
    None
}

/// An issue for each field of `record` that no app of its `type` has. The desk opens no window of an app
/// of `type` `other` or `native`, and a native app is no agent.
pub(crate) fn refuse_fields(
    record: &record::App,
    at: &impl Fn(&str) -> String,
    issues: &mut Issues,
) {
    const WEB: &[AppType] = &[AppType::Web];
    const NATIVE: &[AppType] = &[AppType::Native];
    let details = &record.details;
    let fields = [
        ("details.path", details.path.is_some(), NATIVE),
        ("details.arguments", details.arguments.is_some(), NATIVE),
        ("native", record.native.is_some(), NATIVE),
        ("window", record.window.is_some(), WEB),
        ("session", record.session.is_some(), WEB),
        ("protection", record.protection.is_some(), WEB),
        ("theme", record.theme.is_some(), WEB),
        (
            "agent",
            record.agent.is_some(),
            &[AppType::Web, AppType::Other],
        ),
    ];
    for (field, given, types) in fields {
        if given && !types.contains(&record.type_) {
            let problem = format!("an app of `type` `{}` has no `{field}`", record.type_);
            issues.push(Issue::new(at(field), problem, "remove it"));
        }
    }
}

/// Splits a resolved app URL into where it loads from. A `file:` URL names the entry page
/// of a static bundle, whose folder is the bundle's root.
pub(crate) fn app_source(url: Url) -> AppSource {
    if url.scheme() != "file" {
        return AppSource::Remote(url);
    }
    let root = url.join("./").unwrap_or_else(|_| url.clone());
    let folder = root.path().strip_suffix('/').unwrap_or(root.path());
    let mut entry = url.path().strip_prefix(folder).unwrap_or("/").to_owned();
    for (mark, part) in [('?', url.query()), ('#', url.fragment())] {
        if let Some(part) = part {
            entry.push(mark);
            entry.push_str(part);
        }
    }
    debug_assert!(entry.starts_with('/'));
    AppSource::Bundle { root, entry }
}
