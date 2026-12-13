---
'@qordia/cli': minor
'@qordia/theme': minor
---

Add `qordia theme validate [<folder>]`, which checks a theme package as the runtime does (no code,
tokens that resolve and fill the theme contract in each mode) and also fails text below WCAG 2.2 AA
contrast, exiting with 1. A folder with a `package.json` is checked as npm would install it.
`@qordia/theme/engine` adds `validateFolder(path, files?)`, which checks a theme's folder, or only
the files named of it, reading it as the runtime does: it lists every file and reads only those the
check needs.
