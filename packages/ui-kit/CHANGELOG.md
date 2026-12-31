# @qordia/ui-kit

## 0.1.0

### Minor Changes

- 7c4f5b8: On a desk that gives its apps `categories` in the manifest, the dock starts with an **All apps** button. It
  opens a menu of every app by name under its categories, to open or pin it. An app in a category then has a
  button in the dock only while it is pinned or open. The dock's setting `showMenu` `false` leaves the menu
  out, and gives each app its button again.
  
  `windows.apps()` answers with each app's `categories` (the type `DeskApp`), and `moveByKeys` in
  `@qordia/ui-kit` has the arrow keys, Home and End move between the buttons of a list, as in a pick list.
  
  A module that keeps an edge of the screen can move or resize its window at any time. In the two seconds after
  it got the edge, the desk took such a move for one by the system, and put the window back.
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
- ebcd87a: `@qordia/ui-kit` takes its look from the desk's theme tokens, such as `--q-color-border`, in
  place of the variables it read before (`--q-text`, `--q-surface`, `--q-border`, `--q-accent`,
  `--q-hover`, `--q-radius` and `--q-font`), which a page that set them must rename.
  `tokenVar(token)` gives a token's CSS value, with the kit's fallback. A module page's root element has
  `data-q-backdrop` while the theme shows a backdrop behind module windows, and the kit then leaves
  the page's background clear. `theme.subscribe(handler)` calls back with the look now and each new
  one.
- e4c2b08: Qordia's modules meet WCAG 2.2 AA as far as axe and the keyboard show. The dock shows each channel's number
  in its colour, on buttons big enough to press, and its command gives it the keyboard. The launcher says how
  many results there are, and notifications are announced to screen readers. The keyboard focus and the picked
  tab show in contrast themes, and the notification history's header no longer covers what has the keyboard.
  `adoptKit` draws a ring around whatever has the focus, and a module's page has the module's title. Windows
  with a title bar zoom with Ctrl and the mouse wheel, + or -, on Windows. An app with `theme.inject` `off` no
  longer starts in the desk's colour scheme for a moment. See `docs/accessibility.md`.
- 612fc82: The dock is a module, `@qordia/dock`, which the runtime ships and a desk without a `modules` list
  gets. It is a bar along an edge of the primary monitor (its `position` setting: `left`, `top` or
  `bottom`) with a tile for each of the desk's apps, each open app window with a swatch of its user
  channel, which puts it on another, and the desk's dock items. Its command `qordia.dock.show` puts
  it back after the user closes or minimises it.
  
  - `@qordia/module`: exports the `WindowInfo` type.
  - The runtime: a module's window without a frame has no shadow. On Windows, the shadow came with an
    invisible frame, so `setBounds` put its content 7 pixels right of where the module asked, at
    150%.
  - `@qordia/ui-kit`: `adoptKit(css)` adds the page's own styles after the kit's, the `q-flat`
    class is a borderless button, `serially()` runs a task once at a time, and `onScaleChange()`
    hears when the page's scale changes.
- 612fc82: The intent resolver is a module, `@qordia/intent-resolver`, which the runtime ships and a desk
  without a `modules` list gets. When more than one app or window can handle an intent, it asks the
  user, telling an app's open windows apart by number, user channel and whether one is in use.
  
  - `@qordia/module`: `ctx.intents.onChoose(handler)`, with `intents.resolve`, makes a module the
    desk's intent resolver.
  - `@qordia/ui-kit`, new: the look and controls of Qordia's own modules, `adoptKit()` and
    `pickList()`, for any module or app.
  - `@qordia/protocol`: the `choice.requested` and `choice.cancelled` events.
  - `@qordia/sdk-fdc3`: `askUser(ipc)`, the chooser that asks the desk's resolver, now with the
    raise's context.
  - `@qordia/testing`: without `chooseIntent`, the resolver module in `modules` asks; a desk without
    one cancels.
- 612fc82: The launcher is a module, `@qordia/launcher`, which the runtime ships and a desk without a
  `modules` list gets, first. It is a search box that lists the desk's apps, the user's saved
  workspaces and the other modules' commands as the user types, and opens or runs the one they pick.
  Its command `qordia.launcher.show` shows it.
  
  - The runtime: the tray menu lists the modules' commands that have `"tray": true`, in the desk's
    order, above Sign out and Quit, in place of Show launcher. Picked while nobody is signed in, one
    shows the sign-in page.
  - `@qordia/ui-kit`: `failures(who)` answers how to log what a module could not do, such as
    `failures('the dock')('hide')` for a promise's `catch`.
- 612fc82: The notification center is a module, `@qordia/notification-center`, which the runtime ships and a
  desk without a `modules` list gets. It shows up to three notifications in the corner of the
  primary monitor for eight seconds each, and a button raises its intent with the notification's
  context and metadata.
  
  - `@qordia/protocol`: a module's `window` takes `focusable`. Turned off, a click on the window
    leaves the keyboard with the app the user works in, as for toasts.
  - `@qordia/ui-kit`: `toast()`, a notification's card, and `button()`.
  - The runtime: on Windows, a module's window takes the keyboard only with
    `show({ focus: true })`, as `@qordia/module` says. Before, showing it always did. Elsewhere it
    still does.
- 612fc82: The notification center keeps the session's last fifty notifications in a history panel, which
  its dock item and its command `qordia.notification-center.history` show. The panel takes the
  keyboard, and closes with Escape or once the user goes to another window. Two settings: `durationSeconds`, how long each notification shows
  in the corner, and `toasts`, `desk` or `os`, where new ones show.
  
  - `@qordia/module`: `notifications.showOnSystem(notification)` has the operating system show a
    notification the center was given, and resolves with whether it does, as the system shows five
    in ten seconds at most.
  - `@qordia/module`: `window.place(where)` moves the module's window, then sets its bounds with the
    monitors read again, as a move to a monitor of another scale changes their pixels. The dock and
    the notification center place their windows with it.
  - `@qordia/ui-kit`: `closeButton(onClose)`, the × of a toast or a panel. Its class is now
    `q-close`, not `q-toast-close`.
  - The runtime: `show_on_system`, for the module granted `notifications.manage` first. A
    notification it shows is at most 64 KiB, like any other.

### Patch Changes

- Updated dependencies [be56eee]
- Updated dependencies [3f8581a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
  - @qordia/theme@0.1.0

## 0.1.0-rc.2

### Patch Changes

- Updated dependencies [3f8581a]
  - @qordia/theme@0.1.0-rc.2

## 0.1.0-rc.1

### Patch Changes

- @qordia/theme@0.1.0-rc.1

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
- ebcd87a: `@qordia/settings`, Qordia's settings page: every setting of the desk, each with a control drawn
  from its declaration, and the key of each command, with where each comes from, for the user to give
  their own or take it back. What machine policy locks shows as locked. The runtime ships it, and a
  desk without a `modules` list gets it, with its command `qordia.settings.show` in the tray menu.
  
  `@qordia/ui-kit` gains `redraw` and `focusKey`, which keep the keyboard on the same element as a
  page redraws, as the dock and the settings page do. `CommandInfo` gains `moduleTitle`, the name of
  the module that runs the command.
- ebcd87a: `@qordia/ui-kit` takes its look from the desk's theme tokens, such as `--q-color-border`, in
  place of the variables it read before (`--q-text`, `--q-surface`, `--q-border`, `--q-accent`,
  `--q-hover`, `--q-radius` and `--q-font`), which a page that set them must rename.
  `tokenVar(token)` gives a token's CSS value, with the kit's fallback. A module page's root element has
  `data-q-backdrop` while the theme shows a backdrop behind module windows, and the kit then leaves
  the page's background clear. `theme.subscribe(handler)` calls back with the look now and each new
  one.
- e4c2b08: Qordia's modules meet WCAG 2.2 AA as far as axe and the keyboard show. The dock shows each channel's number
  in its colour, on buttons big enough to press, and its command gives it the keyboard. The launcher says how
  many results there are, and notifications are announced to screen readers. The keyboard focus and the picked
  tab show in contrast themes, and the notification history's header no longer covers what has the keyboard.
  `adoptKit` draws a ring around whatever has the focus, and a module's page has the module's title. Windows
  with a title bar zoom with Ctrl and the mouse wheel, + or -, on Windows. An app with `theme.inject` `off` no
  longer starts in the desk's colour scheme for a moment. See `docs/accessibility.md`.
- 612fc82: The dock is a module, `@qordia/dock`, which the runtime ships and a desk without a `modules` list
  gets. It is a bar along an edge of the primary monitor (its `position` setting: `left`, `top` or
  `bottom`) with a tile for each of the desk's apps, each open app window with a swatch of its user
  channel, which puts it on another, and the desk's dock items. Its command `qordia.dock.show` puts
  it back after the user closes or minimises it.
  
  - `@qordia/module`: exports the `WindowInfo` type.
  - The runtime: a module's window without a frame has no shadow. On Windows, the shadow came with an
    invisible frame, so `setBounds` put its content 7 pixels right of where the module asked, at
    150%.
  - `@qordia/ui-kit`: `adoptKit(css)` adds the page's own styles after the kit's, the `q-flat`
    class is a borderless button, `serially()` runs a task once at a time, and `onScaleChange()`
    hears when the page's scale changes.
- 612fc82: The intent resolver is a module, `@qordia/intent-resolver`, which the runtime ships and a desk
  without a `modules` list gets. When more than one app or window can handle an intent, it asks the
  user, telling an app's open windows apart by number, user channel and whether one is in use.
  
  - `@qordia/module`: `ctx.intents.onChoose(handler)`, with `intents.resolve`, makes a module the
    desk's intent resolver.
  - `@qordia/ui-kit`, new: the look and controls of Qordia's own modules, `adoptKit()` and
    `pickList()`, for any module or app.
  - `@qordia/protocol`: the `choice.requested` and `choice.cancelled` events.
  - `@qordia/sdk-fdc3`: `askUser(ipc)`, the chooser that asks the desk's resolver, now with the
    raise's context.
  - `@qordia/testing`: without `chooseIntent`, the resolver module in `modules` asks; a desk without
    one cancels.
- 612fc82: The launcher is a module, `@qordia/launcher`, which the runtime ships and a desk without a
  `modules` list gets, first. It is a search box that lists the desk's apps, the user's saved
  workspaces and the other modules' commands as the user types, and opens or runs the one they pick.
  Its command `qordia.launcher.show` shows it.
  
  - The runtime: the tray menu lists the modules' commands that have `"tray": true`, in the desk's
    order, above Sign out and Quit, in place of Show launcher. Picked while nobody is signed in, one
    shows the sign-in page.
  - `@qordia/ui-kit`: `failures(who)` answers how to log what a module could not do, such as
    `failures('the dock')('hide')` for a promise's `catch`.
- 612fc82: The notification center is a module, `@qordia/notification-center`, which the runtime ships and a
  desk without a `modules` list gets. It shows up to three notifications in the corner of the
  primary monitor for eight seconds each, and a button raises its intent with the notification's
  context and metadata.
  
  - `@qordia/protocol`: a module's `window` takes `focusable`. Turned off, a click on the window
    leaves the keyboard with the app the user works in, as for toasts.
  - `@qordia/ui-kit`: `toast()`, a notification's card, and `button()`.
  - The runtime: on Windows, a module's window takes the keyboard only with
    `show({ focus: true })`, as `@qordia/module` says. Before, showing it always did. Elsewhere it
    still does.
- 612fc82: The notification center keeps the session's last fifty notifications in a history panel, which
  its dock item and its command `qordia.notification-center.history` show. The panel takes the
  keyboard, and closes with Escape or once the user goes to another window. Two settings: `durationSeconds`, how long each notification shows
  in the corner, and `toasts`, `desk` or `os`, where new ones show.
  
  - `@qordia/module`: `notifications.showOnSystem(notification)` has the operating system show a
    notification the center was given, and resolves with whether it does, as the system shows five
    in ten seconds at most.
  - `@qordia/module`: `window.place(where)` moves the module's window, then sets its bounds with the
    monitors read again, as a move to a monitor of another scale changes their pixels. The dock and
    the notification center place their windows with it.
  - `@qordia/ui-kit`: `closeButton(onClose)`, the × of a toast or a panel. Its class is now
    `q-close`, not `q-toast-close`.
  - The runtime: `show_on_system`, for the module granted `notifications.manage` first. A
    notification it shows is at most 64 KiB, like any other.

### Patch Changes

- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
  - @qordia/theme@0.1.0-rc.0
