---
'@qordia/dock': minor
'@qordia/cli': minor
'@qordia/runtime-win32-x64': minor
'@qordia/runtime-win32-arm64': minor
'@qordia/runtime-darwin-universal': minor
'@qordia/runtime-linux-x64': minor
---

The dock has one button for each app, open or not, in place of a second one for each open window. A line
under it marks an app that is open. Pressing it opens the app, or brings its window to the front, and
shows the windows of an app that has several, with a button for another. `showWindows` `false` leaves this
out, so that a button always opens a window. The dock shows the channel picker of each window only with
`showChannels` on, which it no longer is by default. A desk that runs on macOS, where windows have no
channel menu of their own, turns it on for users to change channels.

`windows.list()` gives the windows in the order they opened.
