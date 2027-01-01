//! Whether the runtime can start a desk headless, with `--headless`: its agent, bridge and
//! extensions run, and it shows nothing (docs/bridge.md).

use qordia_manifest::Manifest;
use qordia_modules::Registry;
use qordia_policy::Policies;
use qordia_types::module_manifest_v1::InterceptionPoint;

use super::{ManifestSource, StartupError, has_flag};

const HEADLESS_FLAG: &str = "--headless";

/// Whether `args` start the desk headless: with `--headless` as an argument of its own, which no
/// link can pass.
#[must_use]
pub fn headless_flag(args: &[String]) -> bool {
    has_flag(args, HEADLESS_FLAG)
}

/// Checks that the desk of `manifest`, from `source`, can run headless under `policies`: programs
/// join it over its bridge, and nothing in it waits for its user, whom a headless desk shows
/// nothing.
///
/// # Errors
///
/// [`StartupError::NotHeadless`] for a desk that no program joins, one whose bridge machine policy
/// closes, one whose users sign in, or one from a link, which opens only once its user confirms it.
pub fn check_headless(
    source: &ManifestSource,
    manifest: &Manifest,
    policies: &Policies,
) -> Result<(), StartupError> {
    let why = if !manifest.has_programs() {
        "it has no app of type other, no native app that speaks FDC3 and no extension"
    } else if !policies.bridge() {
        "machine policy closes its bridge (BridgeEnabled)"
    } else if manifest.auth().is_some() {
        "its users sign in, and a headless desk has no window to sign in from"
    } else if source.is_from_link() {
        "a desk from a link opens once its user confirms it, so pass --manifest <URL>"
    } else {
        return Ok(());
    };
    Err(StartupError::NotHeadless(why))
}

/// Checks that the desk with `modules` can run headless: none of them sees broadcasts before they
/// are delivered, as a module does that only in its page, which a headless desk never opens. Its
/// programs' broadcasts would go uninspected.
///
/// # Errors
///
/// [`StartupError::NotHeadless`] when a module intercepts broadcasts.
pub fn check_headless_modules(modules: &Registry) -> Result<(), StartupError> {
    if modules
        .interceptors(InterceptionPoint::Fdc3Broadcast)
        .is_empty()
    {
        return Ok(());
    }
    let why = "its modules intercept broadcasts, which they do only in a window";
    Err(StartupError::NotHeadless(why))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::{Value, json};
    use url::Url;

    use super::*;
    use crate::startup::tests::{args, policies};

    #[test]
    fn only_an_argument_of_its_own_starts_a_desk_headless() {
        assert!(headless_flag(&args(&[
            "--headless",
            "--manifest",
            "qordia.json"
        ])));
        assert!(!headless_flag(&args(&[
            "qordia://launch?manifest=https://acme.example/q.json&--headless"
        ])));
    }

    fn manifest(apps: Value, auth: Option<Value>) -> Manifest {
        let mut desk = json!({ "platform": { "id": "ci", "name": "CI" } });
        desk["apps"] = apps;
        if let Some(auth) = auth {
            desk["auth"] = auth;
        }
        let location = Url::parse("https://desks.acme.example/qordia.json").unwrap();
        qordia_manifest::parse(desk.to_string().as_bytes(), &location).unwrap()
    }

    fn prices() -> Value {
        json!([{ "appId": "prices", "title": "Prices", "type": "other", "details": {} }])
    }

    #[test]
    fn a_desk_runs_headless_only_with_programs_and_nothing_that_waits_for_its_user() {
        let file = ManifestSource::File(PathBuf::from("qordia.json"));
        let open = policies(None);
        let why = |source: &ManifestSource, manifest: Manifest, policies: &Policies| {
            let refused = check_headless(source, &manifest, policies).unwrap_err();
            refused
                .to_string()
                .replace("this desk cannot run headless: ", "")
        };
        assert_eq!(
            check_headless(&file, &manifest(prices(), None), &open),
            Ok(())
        );
        let chart = json!([{ "appId": "chart", "title": "Chart", "type": "web",
            "details": { "url": "https://apps.acme.example/chart" } }]);
        let idle = why(&file, manifest(chart, None), &open);
        assert_eq!(
            idle,
            "it has no app of type other, no native app that speaks FDC3 and no extension"
        );
        let closed = policies(Some(json!({ "BridgeEnabled": false })));
        let closing = why(&file, manifest(prices(), None), &closed);
        assert_eq!(closing, "machine policy closes its bridge (BridgeEnabled)");
        let auth = json!({ "issuer": "https://login.acme.example", "clientId": "desk" });
        let signing_in = why(&file, manifest(prices(), Some(auth)), &open);
        assert!(signing_in.starts_with("its users sign in"));
        let url = Url::parse("https://desks.acme.example/qordia.json").unwrap();
        let link = ManifestSource::Url {
            url: url.clone(),
            from_link: true,
        };
        assert!(why(&link, manifest(prices(), None), &open).starts_with("a desk from a link"));
        let typed = ManifestSource::Url {
            url,
            from_link: false,
        };
        assert_eq!(
            check_headless(&typed, &manifest(prices(), None), &open),
            Ok(())
        );
    }
}
