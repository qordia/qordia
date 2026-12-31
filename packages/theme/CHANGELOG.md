# @qordia/theme

## 0.1.0

### Minor Changes

- 3f8581a: Agents may change things on the desk once its user agrees: open an app, share a context, raise an
  intent, arrange windows, save or open a workspace, and show a notification. The desk asks in a window
  of its own, which no app, module or program can answer, and anything but a yes is a no. A window that
  an agent changed says so, and the tray lists what each agent did and stops it. Machine policy can
  have reads ask too (`AgentApprovals`) and take "Allow until sign-out" away (`AgentStandingGrants`).
  In tests, `createDesk` takes `approve`, which answers as the user would. See `docs/agents.md`.
- ebcd87a: Add `qordia add theme <package> [--manifest <qordia.json>]`. It checks the one version of a theme
  npm's registry lists, as `qordia theme validate` checks a folder, with what the registry says of it,
  and if the runtime would load it, installs that version where npm keeps the desk's packages, with no
  install script run, and names it as the desk's theme. `@qordia/theme/engine` adds
  `validateTarball()`, which checks a theme's `.tgz` against its integrity, and `checkPackageJson()`.
  A theme or a string package may no longer list dependencies in its `package.json`, nor hold an
  `npm-shrinkwrap.json` or a `node_modules` folder, and a pinned package's `.tgz` may no longer hold
  one path twice or anything after the end of its archive: the runtime and `qordia theme validate`
  refuse them.
- ebcd87a: A desk's manifest may list string packages (`strings`: each a `source` and `integrity`), and a
  theme may name a folder of strings (`strings` in `qordia-theme.json`). New types for a string
  package's manifest (`StringsManifest`), a catalog of one locale (`Catalog`, `Message`, `Plural`)
  and what a module's page gets with `get_strings` (`StringsInfo`: the chain of locales, and its
  module's strings in each of them). The desk's own setting `qordia.desk.locale` picks the locale.
  Audit records have the new types `strings.loaded` and `strings.rejected`, about a string package
  (`strings`).
  
  `validateTheme` also checks the catalogs of a theme's strings folder, as a desk refuses a theme
  whose strings are not valid.
- ebcd87a: Add `qordia theme new <folder>`, which writes Qordia's default theme into a new or empty folder to
  start a theme from, with the id and the name of the folder's name. `@qordia/theme/engine` adds
  `defaultThemeFiles()`: the default theme's files, as the runtime has them.
- ebcd87a: New package: Qordia's theme contract for apps. `@qordia/theme/theme.css` is the default theme as
  `--q-*` CSS custom properties, `@qordia/theme/tailwind.css` gives Tailwind v4 utilities over them,
  `cssVar()` names each token's property, and `@qordia/theme/engine` checks and resolves a theme
  package in Node.js with the runtime's own code, compiled to WebAssembly.
- ebcd87a: Add `qordia theme preview [<folder>] [--port <port>] [--no-open]`. It checks a theme as
  `qordia theme validate` does, then serves on this computer a gallery of Qordia's own modules in it,
  in light, dark and high contrast, and opens it in the browser. `@qordia/theme/engine` adds
  `resolveFolder()`, which resolves the theme in a folder for a mode, and each resolved theme now
  gives its tokens' `variables`, each CSS value by its custom property.
- ebcd87a: Add `qordia theme validate [<folder>]`, which checks a theme package as the runtime does (no code,
  tokens that resolve and fill the theme contract in each mode) and also fails text below WCAG 2.2 AA
  contrast, exiting with 1. A folder with a `package.json` is checked as npm would install it.
  `@qordia/theme/engine` adds `validateFolder(path, files?)`, which checks a theme's folder, or only
  the files named of it, reading it as the runtime does: it lists every file and reads only those the
  check needs.

### Patch Changes

- be56eee: The runtime comes with the licences of the packages of others that it holds, each with where its source
  is, in `licenses/THIRD_PARTY_NOTICES.txt` beside its program, or in its app's resources on macOS, with
  Qordia's own licences. The About window links to them, in words that the string `aboutNotices` gives. The
  npm packages that hold WebAssembly have their own `THIRD_PARTY_NOTICES.txt`, and every npm package has
  Qordia's licences.
- Updated dependencies [16539ab]
- Updated dependencies [63f70b0]
- Updated dependencies [022a552]
- Updated dependencies [b260c5b]
- Updated dependencies [022a552]
- Updated dependencies [022a552]
- Updated dependencies [b260c5b]
- Updated dependencies [b260c5b]
- Updated dependencies [6265f9f]
- Updated dependencies [2676b7c]
- Updated dependencies [63f70b0]
- Updated dependencies [f972fe4]
- Updated dependencies [b260c5b]
- Updated dependencies [83d9856]
- Updated dependencies [83d9856]
- Updated dependencies [3f8581a]
- Updated dependencies [540c9da]
- Updated dependencies [ccf8993]
- Updated dependencies [70eed3f]
- Updated dependencies [c1b6d6c]
- Updated dependencies [ea2e01d]
- Updated dependencies [ea2e01d]
- Updated dependencies [ea2e01d]
- Updated dependencies [55840fa]
- Updated dependencies [55840fa]
- Updated dependencies [8866f99]
- Updated dependencies [1538de0]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [e413f06]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [ce2b89d]
- Updated dependencies [2ee7bdb]
- Updated dependencies [e6a1574]
- Updated dependencies [1b11dcb]
- Updated dependencies [1b11dcb]
- Updated dependencies [8ffb62a]
- Updated dependencies [454016f]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [1eb223a]
- Updated dependencies [7dabeb5]
- Updated dependencies [7dabeb5]
- Updated dependencies [7dabeb5]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
  - @qordia/protocol@0.1.0

## 0.1.0-rc.2

### Minor Changes

- 3f8581a: Agents may change things on the desk once its user agrees: open an app, share a context, raise an
  intent, arrange windows, save or open a workspace, and show a notification. The desk asks in a window
  of its own, which no app, module or program can answer, and anything but a yes is a no. A window that
  an agent changed says so, and the tray lists what each agent did and stops it. Machine policy can
  have reads ask too (`AgentApprovals`) and take "Allow until sign-out" away (`AgentStandingGrants`).
  In tests, `createDesk` takes `approve`, which answers as the user would. See `docs/agents.md`.

### Patch Changes

- Updated dependencies [83d9856]
- Updated dependencies [83d9856]
- Updated dependencies [3f8581a]
- Updated dependencies [540c9da]
- Updated dependencies [ccf8993]
- Updated dependencies [beb596d]
  - @qordia/protocol@0.1.0-rc.2

## 0.1.0-rc.1

### Patch Changes

- Updated dependencies [e413f06]
  - @qordia/protocol@0.1.0-rc.1

## 0.1.0-rc.0

### Minor Changes

- ebcd87a: Add `qordia add theme <package> [--manifest <qordia.json>]`. It checks the one version of a theme
  npm's registry lists, as `qordia theme validate` checks a folder, with what the registry says of it,
  and if the runtime would load it, installs that version where npm keeps the desk's packages, with no
  install script run, and names it as the desk's theme. `@qordia/theme/engine` adds
  `validateTarball()`, which checks a theme's `.tgz` against its integrity, and `checkPackageJson()`.
  A theme or a string package may no longer list dependencies in its `package.json`, nor hold an
  `npm-shrinkwrap.json` or a `node_modules` folder, and a pinned package's `.tgz` may no longer hold
  one path twice or anything after the end of its archive: the runtime and `qordia theme validate`
  refuse them.
- ebcd87a: A desk's manifest may list string packages (`strings`: each a `source` and `integrity`), and a
  theme may name a folder of strings (`strings` in `qordia-theme.json`). New types for a string
  package's manifest (`StringsManifest`), a catalog of one locale (`Catalog`, `Message`, `Plural`)
  and what a module's page gets with `get_strings` (`StringsInfo`: the chain of locales, and its
  module's strings in each of them). The desk's own setting `qordia.desk.locale` picks the locale.
  Audit records have the new types `strings.loaded` and `strings.rejected`, about a string package
  (`strings`).
  
  `validateTheme` also checks the catalogs of a theme's strings folder, as a desk refuses a theme
  whose strings are not valid.
- ebcd87a: Add `qordia theme new <folder>`, which writes Qordia's default theme into a new or empty folder to
  start a theme from, with the id and the name of the folder's name. `@qordia/theme/engine` adds
  `defaultThemeFiles()`: the default theme's files, as the runtime has them.
- ebcd87a: New package: Qordia's theme contract for apps. `@qordia/theme/theme.css` is the default theme as
  `--q-*` CSS custom properties, `@qordia/theme/tailwind.css` gives Tailwind v4 utilities over them,
  `cssVar()` names each token's property, and `@qordia/theme/engine` checks and resolves a theme
  package in Node.js with the runtime's own code, compiled to WebAssembly.
- ebcd87a: Add `qordia theme preview [<folder>] [--port <port>] [--no-open]`. It checks a theme as
  `qordia theme validate` does, then serves on this computer a gallery of Qordia's own modules in it,
  in light, dark and high contrast, and opens it in the browser. `@qordia/theme/engine` adds
  `resolveFolder()`, which resolves the theme in a folder for a mode, and each resolved theme now
  gives its tokens' `variables`, each CSS value by its custom property.
- ebcd87a: Add `qordia theme validate [<folder>]`, which checks a theme package as the runtime does (no code,
  tokens that resolve and fill the theme contract in each mode) and also fails text below WCAG 2.2 AA
  contrast, exiting with 1. A folder with a `package.json` is checked as npm would install it.
  `@qordia/theme/engine` adds `validateFolder(path, files?)`, which checks a theme's folder, or only
  the files named of it, reading it as the runtime does: it lists every file and reads only those the
  check needs.

### Patch Changes

- Updated dependencies [c1b6d6c]
- Updated dependencies [ea2e01d]
- Updated dependencies [ea2e01d]
- Updated dependencies [ea2e01d]
- Updated dependencies [55840fa]
- Updated dependencies [55840fa]
- Updated dependencies [8866f99]
- Updated dependencies [1538de0]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [ce2b89d]
- Updated dependencies [2ee7bdb]
- Updated dependencies [e6a1574]
- Updated dependencies [1b11dcb]
- Updated dependencies [1b11dcb]
- Updated dependencies [8ffb62a]
- Updated dependencies [454016f]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [1eb223a]
- Updated dependencies [7dabeb5]
- Updated dependencies [7dabeb5]
- Updated dependencies [7dabeb5]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
  - @qordia/protocol@0.1.0-rc.0
