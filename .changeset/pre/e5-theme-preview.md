---
'@qordia/cli': minor
'@qordia/theme': minor
---

Add `qordia theme preview [<folder>] [--port <port>] [--no-open]`. It checks a theme as
`qordia theme validate` does, then serves on this computer a gallery of Qordia's own modules in it,
in light, dark and high contrast, and opens it in the browser. `@qordia/theme/engine` adds
`resolveFolder()`, which resolves the theme in a folder for a mode, and each resolved theme now
gives its tokens' `variables`, each CSS value by its custom property.
