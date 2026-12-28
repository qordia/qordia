# 0030: Tabs and snapped windows

- Status: accepted
- Date: 2026-12-28
- Milestones: W1 and W2
- Changes: ADR 0018, which gives each window one webview and the desk no tabs. That stays true of the
  windows Tauri makes; a frame borrows the page of another

## Context

People who work with many small apps group them. They drag windows until they meet and move them as one,
and they stack windows as tabs, reorder those and drag them out again. A saved layout has to bring all of
it back.

ADR 0018 put this off. A window with several webviews needs Tauri's `unstable` feature, which changes
how every window of the desk is found, protected and moved. It said to look again once Tauri has the
feature without `unstable`. That has not happened, so we looked for a way without it.

A prototype compared two, on Windows 11 with one screen at 100% and one at 150%:

- **Lent page.** A frame is a window of the runtime's own, with the system's title bar and a strip of
  tabs. Each app keeps its own window, hidden, and the frame borrows the child window that holds its page
  (`SetParent`).
- **Windows on top.** Each app's window loses its frame and is kept above the area under the strip.

Both keep the page through every move. Two things set them apart. With windows on top, the page trails
its strip as the user drags the frame, up to 16 pixels in a fast drag, as they are two windows of the
system. And it is one window to nobody: each needs its own capture protection, and activation, the
taskbar and screen readers see several. The lent page was never apart from its strip in any frame we
looked at, and is one window to the system. The numbers are in docs/BUILD_PLAN.md, under "Window
milestones".

## Decision

- **Tabs are lent pages.** The frame exists only while it has two tabs or more. An app's own window
  stays its identity: its label, capability, IPC, protection and registry entry do not change.
- **Snapping happens while the user drags,** in the messages the system sends a window then
  (`WM_MOVING` and `WM_SIZING`). So a window meets an edge under the pointer, not after the user lets go.
- **`qordia-windows` holds the arrangement and the maths,** pure and tested without a window. The adapter
  reports what the user did and lays out what it is told.
- **The system calls go in `qordia-sys-windows`** (ADR 0010): the subclass that hears of a drag, and
  lending a page. Moving a group in one batch has a safe wrapper in winsafe already.
- **The strip is a page of the runtime's own,** not a module's: it is part of a window's frame, it has to
  be there when the first tab is, and it works with every module off. It is the first of the runtime's
  pages with a script. It gets a capability with its own few calls, which only change tabs.
- **Only the desk's app windows take part.** The desk moves no window of another program.
- **Saved layouts get version 2,** with the groups and the tabs beside the list of windows. Each window
  in the list still says where it would be by itself. A maximised window comes back maximised, which ADR
  0007 left out.
- **The desk's keys for tabs come after the page's.** The page's own script asks for them if the page did
  not use them, as the desk hears of no key that a page left.

## Consequences

- wry's child window is a detail of wry. We depend on its being there, on `ParentWindow` giving it, and on
  when wry lays it out. A test fails if a new version of wry changes that, and wry is pinned.
- A frame lays its page out itself, at each change of size, place and scale. This is the work that ADR
  0018 did not want for every window; here it is for frames only.
- Whatever asks where an app's window is, or whether it shows, has to ask about its frame. The adapter
  gets one function for that, before anything else.
- A tab behind another is a hidden page, as in a browser. Its messages arrive at once and its timers run
  once a second. An app that has to animate or poll faster while nobody sees it cannot.
- A frame costs one more page, about 20 MB, and one waits hidden so that making tabs is instant.
- A runtime from before version 2 does not open a workspace of version 2, nor save over it. It replaces
  the last session, as with any newer one (ADR 0007), and its tabs and groups are gone.
- macOS has none of this yet. It has window tabs of its own, which are another design.
- If Tauri gets several webviews in a window without `unstable`, the frame can use them, and nothing
  outside the adapter changes.

## What we did not choose

- **Tauri's `unstable` webviews**, for the reasons of ADR 0018.
- **Tabs inside one web page**, with each app in an `iframe`. Apps would share a window's identity,
  permissions and protection, sites that refuse to be framed would not open, and dragging one out would
  load it again.
- **Snapping once the user lets go.** It is simpler and works on macOS too, but the user cannot see where
  a window will go, so it takes several tries.
