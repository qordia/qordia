# @qordia/launcher

## 0.1.0

### Minor Changes

- d71cdd2: The dock floats by default, as long as its buttons need, and the user drags it by its grip: to any
  monitor, to an edge of the primary monitor, where it then lies, and off it again. It has buttons for
  the launcher ("Search") and the settings page. A desk that sets the dock's `reserve` and no
  `position` now has to set `position` too, such as `"left"`, which was the default, as a floating dock
  keeps no edge.
- ebcd87a: More of Qordia's own modules' options as settings: the launcher's `searchApps`, `searchWorkspaces`
  and `searchCommands`, which leave out each kind of thing it finds, its search box saying what it
  searches; the notification center's `position`, the corner its notifications show in; and the
  intent resolver's `layout`, `list` or `compact`, which puts each choice on one line.
- ebcd87a: `ctx.strings.text` takes only the names of the module's English strings, so a misspelt name does
  not compile: `Strings`, `ModuleContext` and `ModuleDefinition` take the names as a type parameter,
  which `defineModule` infers from `strings.en`, so `strings` must have English (`OwnCatalogs`). A
  name with no string warns in the console. `ctx.strings.userLocale` is the user's own locale, the
  first of the chain, which dates and numbers follow, numbers in strings included, though the strings
  may be in another. `closeButton(label, onClose)` and the toast's `close` take the close button's
  name for screen readers from the caller. Qordia's own modules show every string in their code
  through their catalogs, so a string package translates it; they write times and numbers as the
  user's locale does, and lay out right to left for a locale whose script runs so.
- e4c2b08: Qordia's modules meet WCAG 2.2 AA as far as axe and the keyboard show. The dock shows each channel's number
  in its colour, on buttons big enough to press, and its command gives it the keyboard. The launcher says how
  many results there are, and notifications are announced to screen readers. The keyboard focus and the picked
  tab show in contrast themes, and the notification history's header no longer covers what has the keyboard.
  `adoptKit` draws a ring around whatever has the focus, and a module's page has the module's title. Windows
  with a title bar zoom with Ctrl and the mouse wheel, + or -, on Windows. An app with `theme.inject` `off` no
  longer starts in the desk's colour scheme for a moment. See `docs/accessibility.md`.
- 5bdc3e3: The launcher saves the desk's windows as a workspace, under a name the user types, and deletes the
  user's own. Its setting `searchWorkspaces` turns this off too. With no window open, saving a workspace
  now fails with `conflict`, where it stored one that closed every window once opened.
- 612fc82: The launcher is a module, `@qordia/launcher`, which the runtime ships and a desk without a
  `modules` list gets, first. It is a search box that lists the desk's apps, the user's saved
  workspaces and the other modules' commands as the user types, and opens or runs the one they pick.
  Its command `qordia.launcher.show` shows it.
  
  - The runtime: the tray menu lists the modules' commands that have `"tray": true`, in the desk's
    order, above Sign out and Quit, in place of Show launcher. Picked while nobody is signed in, one
    shows the sign-in page.
  - `@qordia/ui-kit`: `failures(who)` answers how to log what a module could not do, such as
    `failures('the dock')('hide')` for a promise's `catch`.

### Patch Changes

- 612fc82: The launcher lists the desk's apps only where the desk grants it `apps.launch`, and the saved
  workspaces only where it grants `workspaces.manage`, rather than logging an error each time it shows.

## 0.1.0-rc.1

### Minor Changes

- 5bdc3e3: The launcher saves the desk's windows as a workspace, under a name the user types, and deletes the
  user's own. Its setting `searchWorkspaces` turns this off too. With no window open, saving a workspace
  now fails with `conflict`, where it stored one that closed every window once opened.

## 0.1.0-rc.0

### Minor Changes

- ebcd87a: More of Qordia's own modules' options as settings: the launcher's `searchApps`, `searchWorkspaces`
  and `searchCommands`, which leave out each kind of thing it finds, its search box saying what it
  searches; the notification center's `position`, the corner its notifications show in; and the
  intent resolver's `layout`, `list` or `compact`, which puts each choice on one line.
- ebcd87a: `ctx.strings.text` takes only the names of the module's English strings, so a misspelt name does
  not compile: `Strings`, `ModuleContext` and `ModuleDefinition` take the names as a type parameter,
  which `defineModule` infers from `strings.en`, so `strings` must have English (`OwnCatalogs`). A
  name with no string warns in the console. `ctx.strings.userLocale` is the user's own locale, the
  first of the chain, which dates and numbers follow, numbers in strings included, though the strings
  may be in another. `closeButton(label, onClose)` and the toast's `close` take the close button's
  name for screen readers from the caller. Qordia's own modules show every string in their code
  through their catalogs, so a string package translates it; they write times and numbers as the
  user's locale does, and lay out right to left for a locale whose script runs so.
- e4c2b08: Qordia's modules meet WCAG 2.2 AA as far as axe and the keyboard show. The dock shows each channel's number
  in its colour, on buttons big enough to press, and its command gives it the keyboard. The launcher says how
  many results there are, and notifications are announced to screen readers. The keyboard focus and the picked
  tab show in contrast themes, and the notification history's header no longer covers what has the keyboard.
  `adoptKit` draws a ring around whatever has the focus, and a module's page has the module's title. Windows
  with a title bar zoom with Ctrl and the mouse wheel, + or -, on Windows. An app with `theme.inject` `off` no
  longer starts in the desk's colour scheme for a moment. See `docs/accessibility.md`.
- 612fc82: The launcher is a module, `@qordia/launcher`, which the runtime ships and a desk without a
  `modules` list gets, first. It is a search box that lists the desk's apps, the user's saved
  workspaces and the other modules' commands as the user types, and opens or runs the one they pick.
  Its command `qordia.launcher.show` shows it.
  
  - The runtime: the tray menu lists the modules' commands that have `"tray": true`, in the desk's
    order, above Sign out and Quit, in place of Show launcher. Picked while nobody is signed in, one
    shows the sign-in page.
  - `@qordia/ui-kit`: `failures(who)` answers how to log what a module could not do, such as
    `failures('the dock')('hide')` for a promise's `catch`.

### Patch Changes

- 612fc82: The launcher lists the desk's apps only where the desk grants it `apps.launch`, and the saved
  workspaces only where it grants `workspaces.manage`, rather than logging an error each time it shows.
