---
'@qordia/protocol': minor
---

The permission `settings.manage` lets a page list every setting of the desk and the key of each
command, with where each comes from and whether machine policy locks it (`list_settings`,
`list_shortcuts`), and give the user's own values and keys or take them back (`set_any_setting`,
`set_shortcut`). A key another command has is refused with `conflict`, naming it in
`details.command`. Pages with the permission hear `desk.settingChanged` when a setting's value for
the user changes. New types: `SettingInfo`, `ShortcutInfo`, `DeskSettingChanged`.
