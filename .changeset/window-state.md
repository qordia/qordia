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

Apps minimise, maximise and restore windows: `windows.minimize`, `windows.maximize` and
`windows.restore`, for their own windows, or for every app's with `windows.manage`. `WindowInfo.state` says
how a window is, and the event `window.stateChanged` tells when that changes. Agents may not use them.
