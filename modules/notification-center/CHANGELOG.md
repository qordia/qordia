# @qordia/notification-center

## 0.1.0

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
- ebcd87a: `ThemeState.theme.notificationSound` is the address of the theme's sound for a new notification,
  when it has one, for a page to play. The notification center plays it for each toast it shows in
  its corner, unless its new `sound` setting is `false`; the system's notifications stay silent.
- e4c2b08: Qordia's modules meet WCAG 2.2 AA as far as axe and the keyboard show. The dock shows each channel's number
  in its colour, on buttons big enough to press, and its command gives it the keyboard. The launcher says how
  many results there are, and notifications are announced to screen readers. The keyboard focus and the picked
  tab show in contrast themes, and the notification history's header no longer covers what has the keyboard.
  `adoptKit` draws a ring around whatever has the focus, and a module's page has the module's title. Windows
  with a title bar zoom with Ctrl and the mouse wheel, + or -, on Windows. An app with `theme.inject` `off` no
  longer starts in the desk's colour scheme for a moment. See `docs/accessibility.md`.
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

- 612fc82: The notification center moves its toasts or its history back to the corner of the primary monitor
  once the monitors change and settle, as when a monitor comes or goes or the resolution, the taskbar
  or another app bar changes. Neither that nor a change of scale shows a window the user has closed
  any more.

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
- ebcd87a: `ThemeState.theme.notificationSound` is the address of the theme's sound for a new notification,
  when it has one, for a page to play. The notification center plays it for each toast it shows in
  its corner, unless its new `sound` setting is `false`; the system's notifications stay silent.
- e4c2b08: Qordia's modules meet WCAG 2.2 AA as far as axe and the keyboard show. The dock shows each channel's number
  in its colour, on buttons big enough to press, and its command gives it the keyboard. The launcher says how
  many results there are, and notifications are announced to screen readers. The keyboard focus and the picked
  tab show in contrast themes, and the notification history's header no longer covers what has the keyboard.
  `adoptKit` draws a ring around whatever has the focus, and a module's page has the module's title. Windows
  with a title bar zoom with Ctrl and the mouse wheel, + or -, on Windows. An app with `theme.inject` `off` no
  longer starts in the desk's colour scheme for a moment. See `docs/accessibility.md`.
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

- 612fc82: The notification center moves its toasts or its history back to the corner of the primary monitor
  once the monitors change and settle, as when a monitor comes or goes or the resolution, the taskbar
  or another app bar changes. Neither that nor a change of scale shows a window the user has closed
  any more.
