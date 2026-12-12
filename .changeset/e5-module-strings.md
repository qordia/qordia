---
'@qordia/i18n': minor
'@qordia/module': minor
'@qordia/ui-kit': minor
'@qordia/dock': minor
'@qordia/inspector': minor
'@qordia/intent-resolver': minor
'@qordia/launcher': minor
'@qordia/notification-center': minor
'@qordia/settings': minor
---

`ctx.strings.text` takes only the names of the module's English strings, so a misspelt name does
not compile: `Strings`, `ModuleContext` and `ModuleDefinition` take the names as a type parameter,
which `defineModule` infers from `strings.en`, so `strings` must have English (`OwnCatalogs`). A
name with no string warns in the console. `ctx.strings.userLocale` is the user's own locale, the
first of the chain, which dates and numbers follow, numbers in strings included, though the strings
may be in another. `closeButton(label, onClose)` and the toast's `close` take the close button's
name for screen readers from the caller. Qordia's own modules show every string in their code
through their catalogs, so a string package translates it; they write times and numbers as the
user's locale does, and lay out right to left for a locale whose script runs so.
