//! What a window of an app or a module loads: its address, the preload that connects its
//! pages, and the pages it may go to.

use qordia_windows::{Content, HostError, Kind, WindowSpec};
use serde_json::{Value, json};
use url::Url;

use crate::theme::{THEME_SCHEME, theme_file_url};
use crate::{bundle_scheme, prefix, scheme_origin};

/// The `window.fdc3` preload, bundled from `@qordia/sdk-fdc3` by `cargo xtask codegen`.
const PRELOAD: &str = include_str!("generated/preload.js");

/// The address of the page of the window of `spec`, as its webview has it.
pub(crate) fn page_address(spec: &WindowSpec) -> Result<Url, HostError> {
    match &spec.content {
        Content::Remote(url) => Ok(url.clone()),
        Content::Bundle { path } => address(&format!("{}{path}", origin(spec))),
    }
}

pub(crate) fn address(url: &str) -> Result<Url, HostError> {
    Url::parse(url).map_err(|error| HostError::Failed(error.to_string()))
}

/// Whether a window of `kind`, whose pages are at `home`, may go to `url`. Tauri gives a page on
/// any of the runtime's schemes the window's local capability, so no window goes to another app's
/// or module's page, or the sign-in page. A module's window stays on its own page.
pub(crate) fn may_visit(kind: Kind, home: &str, url: &Url) -> bool {
    is_at(home, url) || (kind == Kind::App && !served_here(url))
}

/// Whether `url` is a page at `home`, an app's or a module's [`origin`].
pub(crate) fn is_at(home: &str, url: &Url) -> bool {
    let rest = url.as_str().strip_prefix(home);
    rest.is_some_and(|rest| rest.starts_with('/'))
}

/// Whether `url` is on one of the runtime's schemes: Tauri's own, the theme's, or an app's or a
/// module's. On Windows and Android, Tauri serves scheme `x` as `http://x.localhost`, and goes by
/// the first part of the name.
fn served_here(url: &Url) -> bool {
    let scheme = if cfg!(any(windows, target_os = "android")) {
        let name = url
            .host_str()
            .and_then(|host| host.strip_suffix(".localhost"));
        name.and_then(|name| name.split('.').next())
            .unwrap_or_default()
    } else {
        url.scheme()
    };
    let bundle = |kind| {
        scheme
            .strip_prefix(prefix(kind))
            .is_some_and(|r| r.starts_with('-'))
    };
    matches!(scheme, "tauri" | "ipc" | "asset" | THEME_SCHEME)
        || bundle(Kind::App)
        || bundle(Kind::Module)
}

/// The preload for the window of `spec`. It runs before the page's own scripts, on every page
/// the window loads, but installs `window.fdc3`, and the desk's theme, only on the app's own
/// origin: not on a sign-in page or a site the app links to. It finds the window's app instance
/// as `QORDIA_IDENTITY` in the function around it, how many milliseconds its requests may wait for
/// the user's approval as `QORDIA_APPROVAL_WAIT_MS`, and the desk's theme as `QORDIA_THEME`, null when its pages get none, so it leaves no globals behind
/// but `window.fdc3` and the page's connection, `window.__QORDIA__`.
pub(crate) fn preload(spec: &WindowSpec) -> String {
    let origin = Value::String(origin(spec));
    let identity = json!({
        "appId": spec.app.as_str(),
        "instanceId": spec.instance.to_string(),
    });
    let (wait, theme) = (spec.approval_wait.as_millis(), page_theme(spec));
    scoped(&format!(
        "if (location.origin !== {origin}) return;\nconst QORDIA_IDENTITY = {identity};\nconst QORDIA_APPROVAL_WAIT_MS = {wait};\nconst QORDIA_THEME = {theme};\n{PRELOAD}"
    ))
}

/// `script` in a function of its own, so that it leaves no globals behind.
pub(crate) fn scoped(script: &str) -> String {
    format!("(function () {{\n\"use strict\";\n{script}\n}})();\n")
}

/// The desk's theme for the pages of `spec`, as the preload takes it: its custom properties, and
/// its fonts, each at its address on the theme's scheme. Null when they get none.
fn page_theme(spec: &WindowSpec) -> Value {
    let Some(theme) = &spec.theme else {
        return Value::Null;
    };
    let fonts = theme.fonts.iter().filter_map(|font| {
        Some(json!({
            "family": font.family,
            "src": theme_file_url(&font.file)?,
            "weight": font.weight,
            "style": if font.italic { "italic" } else { "normal" },
        }))
    });
    json!({ "variables": theme.variables, "fonts": fonts.collect::<Vec<_>>() })
}

/// The origin of the app's pages, as `location.origin` gives it.
pub(crate) fn origin(spec: &WindowSpec) -> String {
    match &spec.content {
        Content::Remote(url) => url.origin().ascii_serialization(),
        Content::Bundle { .. } => scheme_origin(&bundle_scheme(spec.kind, &spec.key)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::time::Duration;
    use qordia_core::fakes::SequentialIdGen;
    use qordia_core::{AppId, AppKey, InstanceId};
    use qordia_windows::{Keyboard, PageFont, PageTheme, Protection, Size, Storage, Style};

    fn spec(content: Content) -> WindowSpec {
        let app = AppId::parse("Blotter").unwrap();
        WindowSpec {
            kind: Kind::App,
            key: AppKey::of(&app).unwrap(),
            app,
            approval_wait: Duration::ZERO,
            instance: InstanceId::generate(&SequentialIdGen::new()),
            title: "Blotter".to_owned(),
            page_title: false,
            content,
            storage: Storage::default(),
            protection: Protection::default(),
            copy_notice: None,
            spot: None,
            size: Size::DEFAULT,
            maximised: false,
            tab: false,
            resizable: true,
            keyboard: Keyboard::AtOnce,
            style: Style::NORMAL,
            theme: None,
            translucent: false,
        }
    }

    #[test]
    fn bundles_load_from_their_own_origin_and_sites_from_their_address() {
        let bundle = spec(Content::Bundle {
            path: "/index.html?x=1".to_owned(),
        });
        let page = page_address(&bundle).unwrap();
        assert_eq!(page.as_str(), served("app-blotter", "/index.html?x=1"));
        let site = Url::parse("https://charts.acme.example/app?x=1").unwrap();
        let page = page_address(&spec(Content::Remote(site.clone()))).unwrap();
        assert_eq!(page, site);
    }

    #[test]
    fn the_preload_names_its_window_in_a_scope_of_its_own() {
        let spec = spec(Content::Remote(
            Url::parse("https://a.example:8443/app/").unwrap(),
        ));
        let script = preload(&spec);
        let identity = format!(
            r#"const QORDIA_IDENTITY = {{"appId":"Blotter","instanceId":"{}"}};"#,
            spec.instance
        );
        assert!(script.starts_with("(function () {"), "{}", &script[..40]);
        assert!(script.contains(r#"if (location.origin !== "https://a.example:8443") return;"#));
        assert!(script.contains(&identity));
        assert!(script.contains("const QORDIA_THEME = null;"));
        assert!(script.contains(PRELOAD.trim_end()));
        assert!(script.ends_with("})();\n"));
    }

    #[test]
    fn the_preload_holds_the_themes_custom_properties_and_fonts() {
        let mut spec = spec(Content::Bundle {
            path: "/".to_owned(),
        });
        let quoted = r#"u"x"</script>"#.to_owned();
        let font = PageFont {
            family: "Acme Sans (acme.brand)".to_owned(),
            file: "assets/acme sans.woff2".to_owned(),
            weight: "400 700".to_owned(),
            italic: true,
        };
        spec.theme = Some(PageTheme {
            variables: [("--q-color-text".to_owned(), quoted)].into(),
            fonts: vec![font],
        });
        let script = preload(&spec);
        let src = served(THEME_SCHEME, "/assets/acme%20sans.woff2");
        let embedded = format!(
            r#"const QORDIA_THEME = {{"fonts":[{{"family":"Acme Sans (acme.brand)","src":"{src}","style":"italic","weight":"400 700"}}],"variables":{{"--q-color-text":"u\"x\"</script>"}}}};"#
        );
        assert!(script.contains(&embedded), "{script}");
    }

    #[test]
    fn a_bundles_pages_have_the_origin_tauri_serves_its_scheme_under() {
        let bundle = spec(Content::Bundle {
            path: "/index.html".to_owned(),
        });
        let expected = if cfg!(windows) {
            "http://app-blotter.localhost"
        } else {
            "app-blotter://localhost"
        };
        assert_eq!(origin(&bundle), expected);
    }

    /// The address of `path` on `scheme`, as Tauri serves it on this platform.
    fn served(scheme: &str, path: &str) -> String {
        format!("{}{path}", scheme_origin(scheme))
    }

    #[test]
    fn no_window_goes_to_another_page_of_the_runtimes_and_a_modules_stays_on_its_own() {
        let bundle = spec(Content::Bundle {
            path: "/".to_owned(),
        });
        let mut module = bundle.clone();
        module.kind = Kind::Module;
        let (app, module) = (origin(&bundle), origin(&module));
        let visits =
            |kind, home: &str, page: &str| may_visit(kind, home, &Url::parse(page).unwrap());
        for (kind, home) in [(Kind::App, &app), (Kind::Module, &module)] {
            assert!(visits(kind, home, &format!("{home}/index.html?x=1")));
            for scheme in ["app-chart", "module-acme-dock", "tauri", THEME_SCHEME] {
                assert!(!visits(kind, home, &served(scheme, "/")), "{scheme}");
            }
        }
        for page in ["https://login.acme.example/", "http://localhost:5173/"] {
            assert!(visits(Kind::App, &app, page));
            assert!(!visits(Kind::Module, &module, page));
        }
        // An address that only starts with the module's origin is not its page. On Windows it is
        // a site of its own, where an app may go; elsewhere it is on the module's scheme.
        let elsewhere = format!("{module}.acme.example/");
        assert_eq!(visits(Kind::App, &app, &elsewhere), cfg!(windows));
        assert!(!visits(Kind::Module, &module, &elsewhere));
    }
}
