//! Stops the user taking out of a window what its [`Protection`] blocks. What each system can stop
//! is in docs/data-protection.md.

use qordia_types::manifest_v1::Allowance;
use qordia_windows::{Protection, WindowSpec};
use serde_json::json;
#[cfg(windows)]
use tauri::WebviewWindow;
use tauri::webview::WebviewWindowBuilder;
use tauri::{Manager, Runtime};

#[cfg(windows)]
use crate::environment::answered;
use crate::webview::scoped;

/// The script that stops what the pages of a window can do themselves, bundled from
/// `@qordia/sdk-fdc3` by `cargo xtask codegen`.
const GUARD: &str = include_str!("generated/guard.js");

/// `builder`, for the window of `spec`, out of which the user may take what its protection allows.
pub(crate) fn protected<'a, R: Runtime, M: Manager<R>>(
    mut builder: WebviewWindowBuilder<'a, R, M>,
    spec: &WindowSpec,
) -> WebviewWindowBuilder<'a, R, M> {
    let protection = spec.protection;
    if protection.capture == Allowance::Block {
        builder = builder.content_protected(true);
    }
    if protection.download == Allowance::Block {
        builder = builder.on_download(|_, _| false);
    }
    if [protection.print, protection.download].contains(&Allowance::Block) {
        // WebView2 turns off all of the browser's keys or none, so those that find and reload go too.
        builder = builder.browser_accelerator_keys(false);
    }
    if limits_browser(protection) || spec.copy_notice.is_some() {
        builder = builder
            .initialization_script_for_all_frames(guard(protection, spec.copy_notice.as_deref()));
    }
    builder
}

/// Whether `protection` takes away some of what a browser's own menu lets its user do.
pub(crate) fn limits_browser(protection: Protection) -> bool {
    let free = Protection {
        capture: protection.capture,
        ..Protection::default()
    };
    protection != free
}

/// [`GUARD`], which finds what the user may do, and the notice of copies that stay in the desk, as
/// `QORDIA_GUARD` in the function around it.
fn guard(protection: Protection, copy_notice: Option<&str>) -> String {
    let given = json!({
        "menu": !limits_browser(protection),
        "print": protection.print,
        "download": protection.download,
        "clipboard": protection.clipboard,
        "notice": copy_notice,
    });
    scoped(&format!("const QORDIA_GUARD = {given};\n{GUARD}"))
}

/// Does what is left once `window` is made, to let the user take out of it what `protection` allows.
/// The browser's controls go only from its next page on.
///
/// # Errors
///
/// Why the window is not protected, and must not stay open.
#[cfg(windows)]
pub(crate) fn finish<R: Runtime>(
    window: &WebviewWindow<R>,
    protection: Protection,
) -> Result<(), String> {
    let blocked = |it| it == Allowance::Block;
    // tao asks Windows for it, but does not say if Windows refuses.
    if blocked(protection.capture) && !is_out_of_captures(window) {
        return Err("Windows does not keep the window out of screenshots".to_owned());
    }
    if !limits_browser(protection) {
        return Ok(());
    }
    let (print, save) = (blocked(protection.print), blocked(protection.download));
    let hidden = answered(|hidden| {
        window.with_webview(move |webview| {
            let hide =
                qordia_sys_windows::hide_browser_controls(&webview.controller(), print, save);
            hidden.send(hide).ok();
        })
    })?;
    hidden.map_err(|error| {
        format!("WebView2 keeps its menu and PDF buttons ({error}). Is it up to date?")
    })
}

/// Whether Windows keeps `window` out of screenshots, right after it was asked to. It says no of one that
/// was hidden since, though that is out of them again once it shows.
#[cfg(windows)]
pub(crate) fn is_out_of_captures<R: Runtime>(window: &WebviewWindow<R>) -> bool {
    let affinity = crate::showing::hwnd_of(window).map(|hwnd| hwnd.GetWindowDisplayAffinity());
    matches!(affinity, Some(Ok(winsafe::co::WDA::EXCLUDEFROMCAPTURE)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use qordia_types::manifest_v1::ClipboardReach;

    #[test]
    fn the_guard_finds_what_is_allowed_and_the_notice_of_copies() {
        let protection = Protection {
            print: Allowance::Block,
            clipboard: ClipboardReach::Desk,
            ..Protection::default()
        };
        let given = r#"const QORDIA_GUARD = {"clipboard":"desk","download":"allow","menu":false,"notice":"It \"stays\".","print":"block"};"#;
        assert!(guard(protection, Some(r#"It "stays"."#)).contains(given));
        assert!(guard(protection, None).contains(r#""notice":null"#));
    }

    #[test]
    fn a_window_kept_out_of_captures_only_has_the_browsers_controls() {
        let mut protection = Protection {
            capture: Allowance::Block,
            ..Protection::default()
        };
        assert!(!limits_browser(protection));
        protection.clipboard = ClipboardReach::App;
        assert!(limits_browser(protection));
    }
}
