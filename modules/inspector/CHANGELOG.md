# @qordia/inspector

## 0.1.0

### Minor Changes

- ebcd87a: `ctx.strings.text` takes only the names of the module's English strings, so a misspelt name does
  not compile: `Strings`, `ModuleContext` and `ModuleDefinition` take the names as a type parameter,
  which `defineModule` infers from `strings.en`, so `strings` must have English (`OwnCatalogs`). A
  name with no string warns in the console. `ctx.strings.userLocale` is the user's own locale, the
  first of the chain, which dates and numbers follow, numbers in strings included, though the strings
  may be in another. `closeButton(label, onClose)` and the toast's `close` take the close button's
  name for screen readers from the caller. Qordia's own modules show every string in their code
  through their catalogs, so a string package translates it; they write times and numbers as the
  user's locale does, and lay out right to left for a locale whose script runs so.
- 612fc82: The inspector is a module, `@qordia/inspector`, which the runtime ships and a desk started with
  `--dev` gets after the modules it lists. It shows the desk's windows, its modules and those left
  out, its FDC3 channels with their contexts, each instance's listeners and what happened lately,
  read again each second while its window shows. Its command `qordia.inspector.show` is in the tray
  menu.

## 0.1.0-rc.0

### Minor Changes

- ebcd87a: `ctx.strings.text` takes only the names of the module's English strings, so a misspelt name does
  not compile: `Strings`, `ModuleContext` and `ModuleDefinition` take the names as a type parameter,
  which `defineModule` infers from `strings.en`, so `strings` must have English (`OwnCatalogs`). A
  name with no string warns in the console. `ctx.strings.userLocale` is the user's own locale, the
  first of the chain, which dates and numbers follow, numbers in strings included, though the strings
  may be in another. `closeButton(label, onClose)` and the toast's `close` take the close button's
  name for screen readers from the caller. Qordia's own modules show every string in their code
  through their catalogs, so a string package translates it; they write times and numbers as the
  user's locale does, and lay out right to left for a locale whose script runs so.
- 612fc82: The inspector is a module, `@qordia/inspector`, which the runtime ships and a desk started with
  `--dev` gets after the modules it lists. It shows the desk's windows, its modules and those left
  out, its FDC3 channels with their contexts, each instance's listeners and what happened lately,
  read again each second while its window shows. Its command `qordia.inspector.show` is in the tray
  menu.
