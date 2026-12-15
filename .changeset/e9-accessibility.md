---
'@qordia/cli': minor
'@qordia/dock': minor
'@qordia/intent-resolver': minor
'@qordia/launcher': minor
'@qordia/module': minor
'@qordia/notification-center': minor
'@qordia/settings': minor
'@qordia/ui-kit': minor
---

Qordia's modules meet WCAG 2.2 AA as far as axe and the keyboard show. The dock shows each channel's number
in its colour, on buttons big enough to press, and its command gives it the keyboard. The launcher says how
many results there are, and notifications are announced to screen readers. The keyboard focus and the picked
tab show in contrast themes, and the notification history's header no longer covers what has the keyboard.
`adoptKit` draws a ring around whatever has the focus, and a module's page has the module's title. Windows
with a title bar zoom with Ctrl and the mouse wheel, + or -, on Windows. An app with `theme.inject` `off` no
longer starts in the desk's colour scheme for a moment. See `docs/accessibility.md`.
