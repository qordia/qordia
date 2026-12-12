---
'@qordia/protocol': minor
'@qordia/testing': minor
'@qordia/settings': minor
---

String packages give what module manifests say in other locales: an id and `#title` or
`#description`, for a module or a setting, command, dock item or notification action it adds, and
a setting's id, `=` and a value for that value's label. The runtime answers in the user's locale:
`list_settings` gives each setting's title and description and its module's title, and the new
`labels` of an `enum`'s values, which the settings page shows; commands, dock items, the current
module, notification actions and module windows' titles follow too. The runtime's own text, in the
tray, the About page, the sign-in page and system notifications, is under `qordia.desk.`, and the
tray, the About page and the windows' titles change with the locale and the user who signs in. The
test desk takes the new keys.
