---
'@qordia/platform': minor
'@qordia/protocol': minor
'@qordia/cli': minor
'@qordia/testing': minor
'@qordia/runtime-win32-x64': minor
'@qordia/runtime-win32-arm64': minor
'@qordia/runtime-darwin-universal': minor
'@qordia/runtime-linux-x64': minor
---

`windows.hide` and `windows.show` take a window off the screen and the taskbar while its page runs on, and bring
it back without taking the keyboard. `windows.focus` shows a hidden window too. An app may hide its own windows,
and with `windows.manage` those of others. See `docs/platform.md`.
