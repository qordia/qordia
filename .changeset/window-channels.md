---
'@qordia/protocol': minor
'@qordia/cli': minor
'@qordia/runtime-win32-x64': minor
'@qordia/runtime-win32-arm64': minor
'@qordia/runtime-darwin-universal': minor
'@qordia/runtime-linux-x64': minor
---

On Windows each app window shows its user channel as a dot with the channel's number before its title,
and the window's own menu, which opens with Alt+Space or from the dot, changes it. The taskbar keeps the
desk's icon. The channel's name in the title and its colour on the border are off by default. A desk sets
each with `theme.channels` in its manifest, and a user with the settings `qordia.desk.channelIcon`,
`channelName` and `channelBorder`. An app that uses no channels leaves them out with `window.showChannel`
in its manifest entry. See `docs/fdc3.md`.
