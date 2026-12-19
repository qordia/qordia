---
'@qordia/protocol': minor
---

A desk's manifest may name its theme (`theme`: `source`, `integrity`, `mode` and `overrides`).
Pages may call `get_theme`, which answers with the desk's look (`ThemeState`: the mode it shows,
the mode chosen, whether the system asks for less motion, every token and the theme's name), and
`set_theme_mode`, which picks the user's mode. Every page hears `theme.changed` (`ThemeChanged`)
when the look changes, which `DeskEvent` now includes. `ThemeState.locked` says whether machine
policy locks the mode; then `set_theme_mode`, like `set_setting` for any setting it locks, rejects
with `permission_denied` and `details.lockedBy` `policy`.
