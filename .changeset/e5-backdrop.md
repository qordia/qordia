---
'@qordia/protocol': minor
---

`ThemeState.backdrop` says what module windows show behind their pages and title bars now: the
theme's `chrome.backdrop`, `mica` or `acrylic`, or `none` while Windows shows none (before Windows
11 22H2, with its transparency effects off, or in high contrast). A module page paints its own
background while it is `none`, and leaves it clear for the backdrop otherwise.
