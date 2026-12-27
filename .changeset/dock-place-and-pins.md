---
'@qordia/dock': minor
'@qordia/module': minor
'@qordia/cli': minor
'@qordia/runtime-win32-x64': minor
'@qordia/runtime-win32-arm64': minor
'@qordia/runtime-darwin-universal': minor
'@qordia/runtime-linux-x64': minor
---

A floating dock opens where the user left it on that computer, and the user can pin apps, which then come
first in the dock on each of their computers: right-click an app's button, or press Shift+F10 on it, and
press the pin. The dock's setting `pinning` turns pins off. With `showApps` `false` the dock now shows the
pinned apps as well as the open ones.

A module keeps any JSON for the signed-in user with `ctx.state`, which needs no permission: `get`, `set`,
`delete` and `subscribe`, as an app has them, for the module alone. An extension's program has its own
`state` from `@qordia/node`.
