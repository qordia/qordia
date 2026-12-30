---
'@qordia/platform': minor
'@qordia/protocol': minor
'@qordia/testing': minor
'@qordia/cli': minor
'@qordia/runtime-win32-x64': minor
'@qordia/runtime-win32-arm64': minor
'@qordia/runtime-darwin-universal': minor
'@qordia/runtime-linux-x64': minor
---

On Windows, app windows share one window as its tabs. The user drops a window on the title bar of another,
drags tabs along, out and into other windows, and does all of it from the keyboard and from menus too. A page
is not loaded again as it moves, and one behind another tab still hears what others send it. A desk's layouts
keep its tabs.

Windows can have tabs by default. A desk sets `windows.tabs`, `tabIcons`, `tabCloseButtons` and `tabChannels`
in its manifest, a user the settings `qordia.desk.tabs` and its like, and machine policy can lock them.

Apps do it from their code with `windows.tab`, `windows.untab` and `windows.open(appId, { tabWith })`.
`WindowInfo.tabs` lists the windows that share one, and `WindowInfo.shown` says whether a window is in front.
Agents may not use the calls. See `docs/windows.md`.
