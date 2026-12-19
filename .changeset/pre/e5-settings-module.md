---
'@qordia/settings': minor
'@qordia/ui-kit': minor
'@qordia/protocol': minor
---

`@qordia/settings`, Qordia's settings page: every setting of the desk, each with a control drawn
from its declaration, and the key of each command, with where each comes from, for the user to give
their own or take it back. What machine policy locks shows as locked. The runtime ships it, and a
desk without a `modules` list gets it, with its command `qordia.settings.show` in the tray menu.

`@qordia/ui-kit` gains `redraw` and `focusKey`, which keep the keyboard on the same element as a
page redraws, as the dock and the settings page do. `CommandInfo` gains `moduleTitle`, the name of
the module that runs the command.
