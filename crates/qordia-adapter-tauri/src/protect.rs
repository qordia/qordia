//! Stops the user taking out of a window what its [`Protection`] blocks. What each system can stop
//! is in docs/data-protection.md.

use qordia_types::manifest_v1::Allowance;
use qordia_windows::Protection;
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

/// `builder`, for a window out of which the user may take what `protection` allows.
pub(crate) fn protected<R: Runtime, M: Manager<R>>(
    mut builder: WebviewWindowBuilder<'_, R, M>,
    protection: Protection,
) -> WebviewWindowBuilder<'_, R, M> {
    if protection.capture == Allowance::Block {
        builder = builder.content_protected(true);
    }
    if protection.download == Allowance::Block {
        builder = builder.on_download(|_, _| false);
    }
    if limits_browser(protection) {
        // WebView2 turns off all of the browser's keys or none, so those that find and reload go too.
        builder = builder
            .browser_accelerator_keys(false)
            .initialization_script_for_all_frames(guard(protection));
    }
    builder
}

/// Whether `protection` takes away some of what a browser lets its user do.
pub(crate) fn limits_browser(protection: Protection) -> bool {
    [protection.print, protection.download].contains(&Allowance::Block)
}

/// [`GUARD`], which finds what `protection` allows as `QORDIA_GUARD` in the function around it.
fn guard(protection: Protection) -> String {
    let allowed = json!({ "print": protection.print, "download": protection.download });
    scoped(&format!("const QORDIA_GUARD = {allowed};\n{GUARD}"))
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
    if blocked(protection.capture) {
        // tao asks Windows for it, but does not say if Windows refuses.
        let hwnd = window
            .hwnd()
            .and_then(|ours| crate::host::system_handle(ours.0));
        let affinity = hwnd
            .map_err(|e| e.to_string())?
            .map(|hwnd| hwnd.GetWindowDisplayAffinity());
        if !matches!(affinity, Some(Ok(winsafe::co::WDA::EXCLUDEFROMCAPTURE))) {
            return Err("Windows does not keep the window out of screenshots".to_owned());
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guard_finds_what_is_allowed() {
        let script = guard(Protection {
            print: Allowance::Block,
            ..Protection::default()
        });
        assert!(script.contains(r#"const QORDIA_GUARD = {"download":"allow","print":"block"};"#));
    }
}
