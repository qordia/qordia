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

Apps snap windows together from their code, on Windows: `windows.snap` and `windows.unsnap`, a window that
opens snapped to another with `windows.open(appId, { snapTo })`, and `windows.move(..., { group: true })`,
which moves a window with its group. An app needs control of the windows that it moves. Agents may not use
them.
