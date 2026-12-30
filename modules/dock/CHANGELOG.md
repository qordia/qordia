# @qordia/dock

## 0.1.0

### Minor Changes

- 6439edf: The dock has one button for each app, open or not, in place of a second one for each open window. A line
  under it marks an app that is open. Pressing it opens the app, or brings its window to the front, and
  shows the windows of an app that has several, with a button for another. `showWindows` `false` leaves this
  out, so that a button always opens a window. The dock shows the channel picker of each window only with
  `showChannels` on, which it no longer is by default. A desk that runs on macOS, where windows have no
  channel menu of their own, turns it on for users to change channels.
  
  `windows.list()` gives the windows in the order they opened.
- 16539ab: A desk can give the groups in the dock's menu their titles, icons and order, with `categories` in its manifest,
  and give any button that a module has in the dock another icon, with `icons` on the module's entry, by dock
  item id: `{ "source": "@qordia/dock", "icons": { "qordia.dock.menu": "./icons/apps.svg" } }`. An icon is an
  SVG, PNG, WebP or ICO file beside the manifest, or at an https URL. A runtime older than this one does not
  open a desk that has these fields.
  
  The dock's **All apps** button is now a dock item, `qordia.dock.menu`. It runs a new command,
  `qordia.dock.open-menu`, which shows the dock with its menu open and can have a hotkey.
  
  `dock.categories()` in `@qordia/module` gives a module with `apps.launch` the desk's categories, each with its
  title, its icon and its apps. This version of the dock needs a runtime of this version.
- 7c4f5b8: On a desk that gives its apps `categories` in the manifest, the dock starts with an **All apps** button. It
  opens a menu of every app by name under its categories, to open or pin it. An app in a category then has a
  button in the dock only while it is pinned or open. The dock's setting `showMenu` `false` leaves the menu
  out, and gives each app its button again.
  
  `windows.apps()` answers with each app's `categories` (the type `DeskApp`), and `moveByKeys` in
  `@qordia/ui-kit` has the arrow keys, Home and End move between the buttons of a list, as in a pick list.
  
  A module that keeps an edge of the screen can move or resize its window at any time. In the two seconds after
  it got the edge, the desk took such a move for one by the system, and put the window back.
- f5f364e: A floating dock opens where the user left it on that computer, and the user can pin apps, which then come
  first in the dock on each of their computers: right-click an app's button, or press Shift+F10 on it, and
  press the pin. The dock's setting `pinning` turns pins off. With `showApps` `false` the dock now shows the
  pinned apps as well as the open ones.
  
  A module keeps any JSON for the signed-in user with `ctx.state`, which needs no permission: `get`, `set`,
  `delete` and `subscribe`, as an app has them, for the module alone. An extension's program has its own
  `state` from `@qordia/node`.
- d71cdd2: The dock floats by default, as long as its buttons need, and the user drags it by its grip: to any
  monitor, to an edge of the primary monitor, where it then lies, and off it again. It has buttons for
  the launcher ("Search") and the settings page. A desk that sets the dock's `reserve` and no
  `position` now has to set `position` too, such as `"left"`, which was the default, as a floating dock
  keeps no edge.
- 6265f9f: A floating dock keeps its size as its menu opens. On Windows the menu is a panel of its own over or under
  the bar, and what is behind the dock shows between them. The dock's buttons no longer flicker as its menu
  opens or closes above or to the left of them. Under a theme with a `mica` or `acrylic` backdrop the dock is
  solid, in the theme's colours. This version of the dock needs a runtime of this version.
  
  A module's `window.setBounds` takes `parts`, the rectangles of its window that show, and answers whether
  only those do. Given them, it moves and resizes the window at once, holds still what stays in place, and
  resolves once the page has drawn at its new size. `window.backdrop` `false` in `qordia-module.json` keeps a
  module's window solid under a theme with a backdrop.
- 612fc82: The dock signs the user out. On a desk users sign in to, its last tile shows a Sign out button,
  which signs them out, so pressing the tile by mistake closes nothing. It asks for `auth.signOut`.
  
  - `@qordia/module`: `ctx.auth.getSession()` answers the session now, or `null` on a desk users do
    not sign in to. It needs no permission. Exports the `ModuleAuth` and `SessionState` types.
  - The runtime, and so `@qordia/testing`: modules may call `get_session`, which answers `null` on a
    desk users do not sign in to, to the sign-in page too.
- ebcd87a: The dock's settings: `position` also takes `right`, and `floating` for a short bar the user moves
  by its grip; `size` (`small`, `medium`, `large`); `autoHide`, which slides it off its edge while
  the pointer is elsewhere; and `showApps`, `showWindows`, `showChannels` and `showTools`, which
  leave out its parts. Each applies as it changes.
- ebcd87a: `ctx.strings.text` takes only the names of the module's English strings, so a misspelt name does
  not compile: `Strings`, `ModuleContext` and `ModuleDefinition` take the names as a type parameter,
  which `defineModule` infers from `strings.en`, so `strings` must have English (`OwnCatalogs`). A
  name with no string warns in the console. `ctx.strings.userLocale` is the user's own locale, the
  first of the chain, which dates and numbers follow, numbers in strings included, though the strings
  may be in another. `closeButton(label, onClose)` and the toast's `close` take the close button's
  name for screen readers from the caller. Qordia's own modules show every string in their code
  through their catalogs, so a string package translates it; they write times and numbers as the
  user's locale does, and lay out right to left for a locale whose script runs so.
- ebcd87a: A module's setting may declare `"scope": "machine"`, so a user's value of it stays on the computer
  they set it on rather than following them to their others. The dock's `position` and `reserve`
  are such settings now, as each computer's screens may differ; a value a user gave them before
  stays behind with their other settings, so the dock takes the desk's until they set it again.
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
- 612fc82: A module granted the new `screen.reserve` permission can keep a strip along an edge of the primary
  monitor for its window while it shows, with `ctx.window.reserveEdge({ edge, thickness })`, so other
  windows maximise beside it. Only Windows keeps one. The dock's new `reserve` setting turns this on.

### Patch Changes

- 612fc82: A dock that keeps no strip places itself again once the monitors change and settle, within about a
  second, on every system: a monitor comes or goes, the resolution, the taskbar or another app bar
  changes, or a bar moves to another edge. On Windows it also does so at once as the screen or its
  work area changes size. A dock that keeps its strip leaves that to the desk. Neither change, nor a
  change of scale, shows a dock the user has closed or minimised any more.
- 612fc82: The dock shows only what the desk grants it. Without `apps.launch` it has no app tiles and shows
  each window by its first letter, where before it did not start at all; without `windows.manage` it
  lists no open windows; and without `channels.manage` each window's swatch shows its channel but
  offers no other.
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
- 612fc82: `ctx.module.permissions` lists the permissions the module was granted. The dock shows its Sign out
  tile only when it was granted `auth.signOut`.

## 0.1.0-rc.0

### Minor Changes

- 612fc82: The dock signs the user out. On a desk users sign in to, its last tile shows a Sign out button,
  which signs them out, so pressing the tile by mistake closes nothing. It asks for `auth.signOut`.
  
  - `@qordia/module`: `ctx.auth.getSession()` answers the session now, or `null` on a desk users do
    not sign in to. It needs no permission. Exports the `ModuleAuth` and `SessionState` types.
  - The runtime, and so `@qordia/testing`: modules may call `get_session`, which answers `null` on a
    desk users do not sign in to, to the sign-in page too.
- ebcd87a: The dock's settings: `position` also takes `right`, and `floating` for a short bar the user moves
  by its grip; `size` (`small`, `medium`, `large`); `autoHide`, which slides it off its edge while
  the pointer is elsewhere; and `showApps`, `showWindows`, `showChannels` and `showTools`, which
  leave out its parts. Each applies as it changes.
- ebcd87a: `ctx.strings.text` takes only the names of the module's English strings, so a misspelt name does
  not compile: `Strings`, `ModuleContext` and `ModuleDefinition` take the names as a type parameter,
  which `defineModule` infers from `strings.en`, so `strings` must have English (`OwnCatalogs`). A
  name with no string warns in the console. `ctx.strings.userLocale` is the user's own locale, the
  first of the chain, which dates and numbers follow, numbers in strings included, though the strings
  may be in another. `closeButton(label, onClose)` and the toast's `close` take the close button's
  name for screen readers from the caller. Qordia's own modules show every string in their code
  through their catalogs, so a string package translates it; they write times and numbers as the
  user's locale does, and lay out right to left for a locale whose script runs so.
- ebcd87a: A module's setting may declare `"scope": "machine"`, so a user's value of it stays on the computer
  they set it on rather than following them to their others. The dock's `position` and `reserve`
  are such settings now, as each computer's screens may differ; a value a user gave them before
  stays behind with their other settings, so the dock takes the desk's until they set it again.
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
- 612fc82: A module granted the new `screen.reserve` permission can keep a strip along an edge of the primary
  monitor for its window while it shows, with `ctx.window.reserveEdge({ edge, thickness })`, so other
  windows maximise beside it. Only Windows keeps one. The dock's new `reserve` setting turns this on.

### Patch Changes

- 612fc82: A dock that keeps no strip places itself again once the monitors change and settle, within about a
  second, on every system: a monitor comes or goes, the resolution, the taskbar or another app bar
  changes, or a bar moves to another edge. On Windows it also does so at once as the screen or its
  work area changes size. A dock that keeps its strip leaves that to the desk. Neither change, nor a
  change of scale, shows a dock the user has closed or minimised any more.
- 612fc82: The dock shows only what the desk grants it. Without `apps.launch` it has no app tiles and shows
  each window by its first letter, where before it did not start at all; without `windows.manage` it
  lists no open windows; and without `channels.manage` each window's swatch shows its channel but
  offers no other.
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
- 612fc82: `ctx.module.permissions` lists the permissions the module was granted. The dock shows its Sign out
  tile only when it was granted `auth.signOut`.
