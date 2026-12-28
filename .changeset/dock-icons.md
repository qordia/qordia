---
'@qordia/dock': minor
'@qordia/module': minor
'@qordia/protocol': minor
'@qordia/testing': minor
'@qordia/cli': minor
'@qordia/runtime-win32-x64': minor
'@qordia/runtime-win32-arm64': minor
'@qordia/runtime-darwin-universal': minor
'@qordia/runtime-linux-x64': minor
---

A desk can give the groups in the dock's menu their titles, icons and order, with `categories` in its manifest,
and give any button that a module has in the dock another icon, with `icons` on the module's entry, by dock
item id: `{ "source": "@qordia/dock", "icons": { "qordia.dock.menu": "./icons/apps.svg" } }`. An icon is an
SVG, PNG, WebP or ICO file beside the manifest, or at an https URL. A runtime older than this one does not
open a desk that has these fields.

The dock's **All apps** button is now a dock item, `qordia.dock.menu`. It runs a new command,
`qordia.dock.open-menu`, which shows the dock with its menu open and can have a hotkey.

`dock.categories()` in `@qordia/module` gives a module with `apps.launch` the desk's categories, each with its
title, its icon and its apps. This version of the dock needs a runtime of this version.
