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

On Windows, app windows meet each other's edges as the user drags or resizes them, and then stay together:
they move, minimise and come back as one, and the edge they share resizes both. Dragging a window with
Ctrl held takes it out. The menu of each window, which opens with Alt+Space, does both without a mouse. A
desk's layouts keep its groups.

Windows snap by default. A desk sets `windows.snap` and `windows.snapDistance` in its manifest, a user the
settings `qordia.desk.snapWindows` and `qordia.desk.snapDistance`, and machine policy can lock both. A
runtime older than this one does not open a desk whose manifest has `windows`.

`WindowInfo.snapped` lists the windows that a window is snapped to, and the event `window.arranged` tells
when they change. See `docs/windows.md`.
