---
'@qordia/platform': minor
'@qordia/module': minor
'@qordia/testing': minor
---

`settings` in `@qordia/platform` and `ctx.deskSettings` in `@qordia/module` list every setting of
the desk and the key of each command for the signed-in user, with where each comes from and whether
machine policy locks it, and give the user's own values and keys or take them back. They need the
permission `settings.manage`. `SettingValue` now comes from `@qordia/platform`; `@qordia/module`
still exports it. `createDesk(manifest, { locked })` in `@qordia/testing` has machine policy lock
the settings and keys it names as `LockedSettings` entries.
