# @qordia/settings

## 0.1.0

### Minor Changes

- d71cdd2: The dock floats by default, as long as its buttons need, and the user drags it by its grip: to any
  monitor, to an edge of the primary monitor, where it then lies, and off it again. It has buttons for
  the launcher ("Search") and the settings page. A desk that sets the dock's `reserve` and no
  `position` now has to set `position` too, such as `"left"`, which was the default, as a floating dock
  keeps no edge.
- ebcd87a: String packages give what module manifests say in other locales: an id and `#title` or
  `#description`, for a module or a setting, command, dock item or notification action it adds, and
  a setting's id, `=` and a value for that value's label. The runtime answers in the user's locale:
  `list_settings` gives each setting's title and description and its module's title, and the new
  `labels` of an `enum`'s values, which the settings page shows; commands, dock items, the current
  module, notification actions and module windows' titles follow too. The runtime's own text, in the
  tray, the About page, the sign-in page and system notifications, is under `qordia.desk.`, and the
  tray, the About page and the windows' titles change with the locale and the user who signs in. The
  test desk takes the new keys.
- ebcd87a: `ctx.strings.text` takes only the names of the module's English strings, so a misspelt name does
  not compile: `Strings`, `ModuleContext` and `ModuleDefinition` take the names as a type parameter,
  which `defineModule` infers from `strings.en`, so `strings` must have English (`OwnCatalogs`). A
  name with no string warns in the console. `ctx.strings.userLocale` is the user's own locale, the
  first of the chain, which dates and numbers follow, numbers in strings included, though the strings
  may be in another. `closeButton(label, onClose)` and the toast's `close` take the close button's
  name for screen readers from the caller. Qordia's own modules show every string in their code
  through their catalogs, so a string package translates it; they write times and numbers as the
  user's locale does, and lay out right to left for a locale whose script runs so.
- ebcd87a: `@qordia/settings`, Qordia's settings page: every setting of the desk, each with a control drawn
  from its declaration, and the key of each command, with where each comes from, for the user to give
  their own or take it back. What machine policy locks shows as locked. The runtime ships it, and a
  desk without a `modules` list gets it, with its command `qordia.settings.show` in the tray menu.
  
  `@qordia/ui-kit` gains `redraw` and `focusKey`, which keep the keyboard on the same element as a
  page redraws, as the dock and the settings page do. `CommandInfo` gains `moduleTitle`, the name of
  the module that runs the command.
- e4c2b08: Qordia's modules meet WCAG 2.2 AA as far as axe and the keyboard show. The dock shows each channel's number
  in its colour, on buttons big enough to press, and its command gives it the keyboard. The launcher says how
  many results there are, and notifications are announced to screen readers. The keyboard focus and the picked
  tab show in contrast themes, and the notification history's header no longer covers what has the keyboard.
  `adoptKit` draws a ring around whatever has the focus, and a module's page has the module's title. Windows
  with a title bar zoom with Ctrl and the mouse wheel, + or -, on Windows. An app with `theme.inject` `off` no
  longer starts in the desk's colour scheme for a moment. See `docs/accessibility.md`.

## 0.1.0-rc.0

### Minor Changes

- ebcd87a: String packages give what module manifests say in other locales: an id and `#title` or
  `#description`, for a module or a setting, command, dock item or notification action it adds, and
  a setting's id, `=` and a value for that value's label. The runtime answers in the user's locale:
  `list_settings` gives each setting's title and description and its module's title, and the new
  `labels` of an `enum`'s values, which the settings page shows; commands, dock items, the current
  module, notification actions and module windows' titles follow too. The runtime's own text, in the
  tray, the About page, the sign-in page and system notifications, is under `qordia.desk.`, and the
  tray, the About page and the windows' titles change with the locale and the user who signs in. The
  test desk takes the new keys.
- ebcd87a: `ctx.strings.text` takes only the names of the module's English strings, so a misspelt name does
  not compile: `Strings`, `ModuleContext` and `ModuleDefinition` take the names as a type parameter,
  which `defineModule` infers from `strings.en`, so `strings` must have English (`OwnCatalogs`). A
  name with no string warns in the console. `ctx.strings.userLocale` is the user's own locale, the
  first of the chain, which dates and numbers follow, numbers in strings included, though the strings
  may be in another. `closeButton(label, onClose)` and the toast's `close` take the close button's
  name for screen readers from the caller. Qordia's own modules show every string in their code
  through their catalogs, so a string package translates it; they write times and numbers as the
  user's locale does, and lay out right to left for a locale whose script runs so.
- ebcd87a: `@qordia/settings`, Qordia's settings page: every setting of the desk, each with a control drawn
  from its declaration, and the key of each command, with where each comes from, for the user to give
  their own or take it back. What machine policy locks shows as locked. The runtime ships it, and a
  desk without a `modules` list gets it, with its command `qordia.settings.show` in the tray menu.
  
  `@qordia/ui-kit` gains `redraw` and `focusKey`, which keep the keyboard on the same element as a
  page redraws, as the dock and the settings page do. `CommandInfo` gains `moduleTitle`, the name of
  the module that runs the command.
- e4c2b08: Qordia's modules meet WCAG 2.2 AA as far as axe and the keyboard show. The dock shows each channel's number
  in its colour, on buttons big enough to press, and its command gives it the keyboard. The launcher says how
  many results there are, and notifications are announced to screen readers. The keyboard focus and the picked
  tab show in contrast themes, and the notification history's header no longer covers what has the keyboard.
  `adoptKit` draws a ring around whatever has the focus, and a module's page has the module's title. Windows
  with a title bar zoom with Ctrl and the mouse wheel, + or -, on Windows. An app with `theme.inject` `off` no
  longer starts in the desk's colour scheme for a moment. See `docs/accessibility.md`.
