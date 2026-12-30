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

`windows.open(appId, { route })` opens an app at one of its own addresses, such as `/orders/5` or `#/orders`,
and saved layouts bring the window back there. A route stays on the app's scheme, host and port. For another
app's an app needs `windows.manage`, and agents may not use it. See `docs/platform.md`.
