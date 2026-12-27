---
'@qordia/dock': minor
'@qordia/module': minor
'@qordia/protocol': minor
'@qordia/cli': minor
'@qordia/runtime-win32-x64': minor
'@qordia/runtime-win32-arm64': minor
'@qordia/runtime-darwin-universal': minor
'@qordia/runtime-linux-x64': minor
---

A floating dock keeps its size as its menu opens. On Windows the menu is a panel of its own over or under
the bar, and what is behind the dock shows between them. The dock's buttons no longer flicker as its menu
opens or closes above or to the left of them. Under a theme with a `mica` or `acrylic` backdrop the dock is
solid, in the theme's colours. This version of the dock needs a runtime of this version.

A module's `window.setBounds` takes `parts`, the rectangles of its window that show, and answers whether
only those do. Given them, it moves and resizes the window at once, holds still what stays in place, and
resolves once the page has drawn at its new size. `window.backdrop` `false` in `qordia-module.json` keeps a
module's window solid under a theme with a backdrop.
