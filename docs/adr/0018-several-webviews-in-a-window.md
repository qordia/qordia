# 0018: Several webviews in one window

- Status: accepted
- Date: 2026-12-15
- Milestone: E9
- Changes: ADR 0014 (custom title bars wait for Tauri, not for E9)

## Context

Three things need a window with more than one webview: title bars of our own, drawn by a page beside
the app's; the `title-bar` slot, which a module would fill; and docking groups, where apps share a
window as tabs or side by side.

Tauri 2.13 can do it (`Window::add_child`), behind its `unstable` feature. We built a small app with
it on Windows 11, with one screen at 150% and one at 100%, and found:

| What we tried | What happened |
|---|---|
| A frameless window with a title bar page above an app's page | It works. Each page has a process of its own. |
| Finding that window | Tauri no longer lists it as a `WebviewWindow`. `get_webview_window` gives nothing for it, and `webview_windows` leaves it out. |
| Moving it from the 150% screen to the 100% one | The window shrank, and its webviews did not: they stayed 900 pixels wide in a window of 599, so the app was cut off. |
| Moving an app's webview to another window | It works, and the page keeps what it holds in memory. |

## Decision

The runtime does not turn `unstable` on, and each window has one webview. E9 delivers no title bars of
our own, no `title-bar` slot and no docking groups. Themes colour the native title bar, as ADR 0014 has
it.

- **Tauri calls the API unstable.** It may change in any release of Tauri 2, and the runtime is a
  signed binary that every desk of a company depends on.
- **It changes every window at once.** The adapter finds, protects, themes, moves, saves and reloads a
  window as a `WebviewWindow`. All of it would change, also for the windows that have one webview.
- **We would lay webviews out ourselves,** at each change of size and scale, and on two screens the
  first thing users would see is an app that is cut off.

We look at this again when Tauri has the API without `unstable`. Part D of the build plan tracks the
three, with window management.

## Consequences

- Apps have the title bars of the operating system. Windows draws them, so screen readers, the keyboard
  and snap layouts work with them as with any program.
- A desk has no tabs of apps, nor apps side by side in one window. A saved layout puts windows back
  where they were.
- The spike shows that moving a webview keeps its page, so dragging an app out of a group could keep
  what the user typed.
