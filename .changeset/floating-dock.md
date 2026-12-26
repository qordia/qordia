---
'@qordia/dock': minor
'@qordia/launcher': minor
'@qordia/settings': minor
'@qordia/cli': minor
---

The dock floats by default, as long as its buttons need, and the user drags it by its grip: to any
monitor, to an edge of the primary monitor, where it then lies, and off it again. It has buttons for
the launcher ("Search") and the settings page. A desk that sets the dock's `reserve` and no
`position` now has to set `position` too, such as `"left"`, which was the default, as a floating dock
keeps no edge.
