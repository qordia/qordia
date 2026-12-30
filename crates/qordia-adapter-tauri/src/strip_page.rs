//! The page of a strip: the tabs of a window that apps share. Alone of the desk's own pages it has a
//! script, which only the windows of strips get, and which gets the tabs and says what the user asks of
//! one (`schemas/ipc/qordia/strip.v1.json`).

use tauri::{Runtime, WebviewWindow};

#[cfg(windows)]
use crate::screen::physical;

/// What the label of a strip's window starts with.
pub(crate) const LABEL: &str = "strip:";
/// The path of the page on the theme's scheme, and that of its script.
pub(crate) const PATH: &str = "/strip";
pub(crate) const SCRIPT_PATH: &str = "/strip.js";
/// The script, bundled from `@qordia/strip` by `cargo xtask codegen`.
pub(crate) const SCRIPT: &str = include_str!("generated/strip.js");
/// How high the strip is, in logical pixels: a whole number of physical ones on every screen that Windows
/// has a scale for.
pub(crate) const HEIGHT: u32 = 36;

/// The commands that the script calls, which only the windows of strips may.
pub(crate) const COMMANDS: [&str; 3] = ["watch_strip", "lay_strip", "ask_strip"];

/// Whether the window labelled `label` is of a strip.
pub(crate) fn is_strip(label: &str) -> bool {
    label.starts_with(LABEL)
}

/// How much of `window` its strip takes, in logical pixels: none of it while a page in it is full screen.
pub(crate) fn height_in<R: Runtime>(window: &WebviewWindow<R>) -> u32 {
    if is_strip(window.label()) && !window.is_fullscreen().unwrap_or(false) {
        HEIGHT
    } else {
        0
    }
}

/// As [`height_in`], in physical pixels.
#[cfg(windows)]
pub(crate) fn pixels_in<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<i32> {
    Ok(physical(height_in(window), window.scale_factor()?))
}

/// What the page holds.
pub(crate) fn body() -> String {
    format!(
        "<div role=\"tablist\" style=\"height:{HEIGHT}px\"></div>\
         <script defer src=\"{SCRIPT_PATH}\"></script>"
    )
}

/// How the page is laid out over the desk's others, which have no `tablist`. The pages of the apps cover
/// all below the strip. The tab in front looks like the desk's pages, with a line above it, and in a contrast
/// theme, which has no such shades, as the system shows what is picked. A line marks where a window lands
/// that the user holds over the tabs.
pub(crate) const LAYOUT: &str = "main:has([role=tablist]){position:fixed;inset:0 0 auto;place-self:stretch;\
display:block;justify-items:stretch;padding:0;\
background:var(--q-chrome-title-bar-background)}\
[role=tablist]{display:flex;box-sizing:border-box;overflow:auto hidden;\
scrollbar-width:none;padding:var(--q-space-xs) var(--q-space-xs) 0;gap:2px;\
font-size:var(--q-font-size-sm);user-select:none;cursor:default}\
.tab{position:relative;display:flex;align-items:center;gap:6px;flex:0 1 14rem;min-width:4rem;box-sizing:border-box;\
padding:0 var(--q-space-sm);border-radius:var(--q-radius-md) var(--q-radius-md) 0 0;\
color:var(--q-chrome-title-bar-text)}\
.tab:hover{background:var(--q-color-surface-hover);color:var(--q-color-text)}\
.tab.agent{background:var(--q-chrome-agent-background);color:var(--q-chrome-agent-text)}\
.tab[aria-selected=true]{background:var(--q-color-surface);color:var(--q-color-text);\
box-shadow:inset 0 2px var(--q-color-accent)}\
.tab.agent[aria-selected=true]{box-shadow:inset 0 2px var(--q-chrome-agent-background)}\
.before::before,.after::after{content:\"\";position:absolute;inset-block:0;width:4px;\
background:var(--q-color-accent)}\
.before::before{inset-inline-start:-3px}\
.after::after{inset-inline-end:-3px}\
.tab:focus-visible{outline:2px solid var(--q-color-focus);outline-offset:-2px}\
.tab [hidden]{display:none}\
.icon{width:16px;height:16px;flex:none}\
.title{flex:1;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}\
.channel{width:8px;height:8px;flex:none;border-radius:50%;forced-color-adjust:none}\
.close{flex:none;width:18px;line-height:18px;text-align:center;border-radius:var(--q-radius-sm)}\
.close:hover{background:var(--q-color-surface-hover);color:var(--q-color-text)}\
@media(forced-colors:active){.tab[aria-selected=true]{forced-color-adjust:none;\
background:SelectedItem;color:SelectedItemText}\
.before::before,.after::after{forced-color-adjust:none;background:Highlight}}";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_height_is_whole_pixels_at_each_scale() {
        for percent in (100..=500).step_by(25) {
            assert_eq!(HEIGHT * percent % 100, 0, "{percent}%");
        }
    }
}
