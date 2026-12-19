# @qordia/dock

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
