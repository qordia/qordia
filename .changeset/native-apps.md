---
'@qordia/cli': minor
'@qordia/platform': minor
'@qordia/protocol': minor
'@qordia/module': minor
'@qordia/dock': minor
'@qordia/launcher': minor
'@qordia/testing': minor
'@qordia/runtime-win32-x64': minor
'@qordia/runtime-win32-arm64': minor
'@qordia/runtime-darwin-universal': minor
'@qordia/runtime-linux-x64': minor
---

A desk can start programs on the computer, such as Excel or an in-house tool, on Windows. Each is an app of
`type` `native` in the manifest, with a `path` and `arguments`, and the user opens it from the dock and the
launcher. `qordia add app risk --native <path>` lists one, and `qordia doctor` says whether it can start.

`windows.open` opens one too. For a native app it resolves with a `StartedApp`, whose windows the desk does not
have, in place of a `WindowInfo`. In TypeScript, check for `'native' in opened` before you use what only a window
has.

Machine policy has `NativeAppsEnabled` and `AllowedNativeApps`. A desk from the network starts no program that
the computer's policy does not list.
