---
'@qordia/dock': minor
'@qordia/module': minor
'@qordia/platform': minor
'@qordia/ui-kit': minor
'@qordia/cli': minor
'@qordia/runtime-win32-x64': minor
'@qordia/runtime-win32-arm64': minor
'@qordia/runtime-darwin-universal': minor
'@qordia/runtime-linux-x64': minor
---

On a desk that gives its apps `categories` in the manifest, the dock starts with an **All apps** button. It
opens a menu of every app by name under its categories, to open or pin it. An app in a category then has a
button in the dock only while it is pinned or open. The dock's setting `showMenu` `false` leaves the menu
out, and gives each app its button again.

`windows.apps()` answers with each app's `categories` (the type `DeskApp`), and `moveByKeys` in
`@qordia/ui-kit` has the arrow keys, Home and End move between the buttons of a list, as in a pick list.

A module that keeps an edge of the screen can move or resize its window at any time. In the two seconds after
it got the edge, the desk took such a move for one by the system, and put the window back.
