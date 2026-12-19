---
'@qordia/protocol': minor
'@qordia/notification-center': minor
---

`ThemeState.theme.notificationSound` is the address of the theme's sound for a new notification,
when it has one, for a page to play. The notification center plays it for each toast it shows in
its corner, unless its new `sound` setting is `false`; the system's notifications stay silent.
