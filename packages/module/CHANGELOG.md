# @qordia/module

## 0.1.0

### Minor Changes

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
- c1b6d6c: `window.fdc3` is FDC3 3.0. "Coming from FDC3 2.x" in docs/fdc3.md lists what that removes, changes and
  adds.
  
  In `@qordia/react`, `useFdc3Context` now returns `{ context, metadata }`, and `useClearContext` is new.
  
  An app in the desk manifest may have an `fdc3Version`.
  
  Every package needs Node.js 22 or later.
- ebcd87a: `settings` in `@qordia/platform` and `ctx.deskSettings` in `@qordia/module` list every setting of
  the desk and the key of each command for the signed-in user, with where each comes from and whether
  machine policy locks it, and give the user's own values and keys or take them back. They need the
  permission `settings.manage`. `SettingValue` now comes from `@qordia/platform`; `@qordia/module`
  still exports it. `createDesk(manifest, { locked })` in `@qordia/testing` has machine policy lock
  the settings and keys it names as `LockedSettings` entries.
- ebcd87a: New package `@qordia/i18n`: `createStrings(chain, given, own)` looks each string up along a chain
  of locales, such as `fr-CA`, `fr`, `en`, fills its `{placeholders}`, picks its plural form with
  `Intl.PluralRules` and gives the direction its script runs in. `defineModule({ strings })` takes a
  module's own strings, English at least, and `ctx.strings` gives them in the user's locale, with
  those of the desk's theme and string packages over them; the page's `lang` and `dir` are set before
  `activate` runs. `runModule` resolves with what ends the page, which runs `deactivate`. The test
  desk takes `strings` and `locale`, and when the runtime loads a module's window again, as on a
  change of locale, it ends the page there and starts it again.
- ebcd87a: `ctx.strings.text` takes only the names of the module's English strings, so a misspelt name does
  not compile: `Strings`, `ModuleContext` and `ModuleDefinition` take the names as a type parameter,
  which `defineModule` infers from `strings.en`, so `strings` must have English (`OwnCatalogs`). A
  name with no string warns in the console. `ctx.strings.userLocale` is the user's own locale, the
  first of the chain, which dates and numbers follow, numbers in strings included, though the strings
  may be in another. `closeButton(label, onClose)` and the toast's `close` take the close button's
  name for screen readers from the caller. Qordia's own modules show every string in their code
  through their catalogs, so a string package translates it; they write times and numbers as the
  user's locale does, and lay out right to left for a locale whose script runs so.
- ebcd87a: `theme` gives the desk's look: `get()`, `onChange(handler)` for each new look, and `setMode(mode)`
  for the user's mode, which rejects with `permission_denied` when machine policy locks it. Modules
  have it as `ctx.theme`, and React as `useTheme()`. The platform also exports `ThemeState`,
  `ThemeMode` and `ModeChoice`. A test desk's `setSystemLook({ dark, highContrast, reducedMotion })`
  says what its system asks for, and every page hears of the look that follows.
- ebcd87a: A module's setting may declare `"scope": "machine"`, so a user's value of it stays on the computer
  they set it on rather than following them to their others. The dock's `position` and `reserve`
  are such settings now, as each computer's screens may differ; a value a user gave them before
  stays behind with their other settings, so the dock takes the desk's until they set it again.
- ebcd87a: Modules may show some screens of the desk in place of the runtime's own: `contributes.slots`
  names `sign-in`, `splash` or `empty-workspace`, and the first module in the desk's order that
  fills one shows it. The new permission `auth.signIn`, for modules only, lets the module in the
  `sign-in` slot sign the user in with `ctx.auth.signIn()` and `ctx.auth.cancelSignIn()`.
  `ModuleInfo.slot` names the slot a page shows, when the desk opened it for `sign-in` or `splash`.
- ebcd87a: `@qordia/ui-kit` takes its look from the desk's theme tokens, such as `--q-color-border`, in
  place of the variables it read before (`--q-text`, `--q-surface`, `--q-border`, `--q-accent`,
  `--q-hover`, `--q-radius` and `--q-font`), which a page that set them must rename.
  `tokenVar(token)` gives a token's CSS value, with the kit's fallback. A module page's root element has
  `data-q-backdrop` while the theme shows a backdrop behind module windows, and the kit then leaves
  the page's background clear. `theme.subscribe(handler)` calls back with the look now and each new
  one.
- 534e734: `workspaces.publish(name, { role })` gives the team a copy of one of the user's own workspaces, for everyone
  or for one role, and `unpublish` takes it back. Both need the new permission `workspaces.publish`, and
  the user one of the roles in the manifest's `auth.roles.admins`. The audit event
  `workspace.published` is now recorded, with the role.
- e4c2b08: Qordia's modules meet WCAG 2.2 AA as far as axe and the keyboard show. The dock shows each channel's number
  in its colour, on buttons big enough to press, and its command gives it the keyboard. The launcher says how
  many results there are, and notifications are announced to screen readers. The keyboard focus and the picked
  tab show in contrast themes, and the notification history's header no longer covers what has the keyboard.
  `adoptKit` draws a ring around whatever has the focus, and a module's page has the module's title. Windows
  with a title bar zoom with Ctrl and the mouse wheel, + or -, on Windows. An app with `theme.inject` `off` no
  longer starts in the desk's colour scheme for a moment. See `docs/accessibility.md`.
- 612fc82: A channel picker puts app windows on user channels, and windows say which channel they are on.
  
  - `@qordia/platform`: `channels.join(instanceId, channelId)` with the `channels.manage` permission,
    and `windows.apps()`, the desk's apps as FDC3 `AppMetadata`, with `apps.launch`. `WindowInfo.channel` is the user channel of the
    window's app, or `null`, and the `window.channelChanged` event tells when it changes.
  - `@qordia/module`: `ctx.channels`, the same `join`.
  - `@qordia/protocol`: `WindowInfo.channel` and `window.channelChanged`.
- 612fc82: Modules run each other's commands and see the desk's dock items.
  
  - `@qordia/module`: `ctx.commands.handle(id, handler)` handles one of the module's own commands,
    `ctx.commands.execute(id)` runs any module's, and `ctx.commands.list()` lists them all.
    `ctx.dock.items()` lists the dock items, with their icons as `data:` URLs.
  - `@qordia/protocol`: the `CommandInfo`, `DockItemInfo` and `CommandRun` types, and `command.run`
    in `DeskEvent`. A module manifest's dock item icon must be an SVG, PNG, WebP or ICO image.
  - `@qordia/testing`: modules on the test desk use commands and dock items too; dock items there
    have no icons.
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
- 612fc82: A desk started with `--dev` can be inspected. `ctx.inspector.snapshot()` answers a module granted
  `desk.inspect` with the desk as it is: its app windows, its modules and those left out, its FDC3
  channels with their latest contexts, each instance's listeners, and what happened lately, such as
  FDC3 messages, connections and events. On any other desk it rejects with `permission_denied`. `createDesk(manifest, { dev: true })` starts a test desk the same way.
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
- 612fc82: Modules granted `broadcasts.intercept` see each app's broadcast before it is delivered, with
  `ctx.interceptors.handle(id, handler)`, and may block it: the app then gets `AccessDenied`. While
  an interceptor listens, the desk holds each broadcast for its interceptors, in order, each for at
  most a second; a handler that fails or is slow lets the broadcast through, and after three
  timeouts in a row the interceptor is not asked until the module handles it again. Adds the
  `listen_interceptor` and `answer_interceptor` commands and the `interception.requested` event.
- 612fc82: `@qordia/module` writes modules: `defineModule()` runs a module's code in its window, with a
  context of its own: the module, its `window.fdc3`, its window, the desk's app windows, events and
  workspaces, and signing out. `@qordia/protocol` has the `ModuleInfo` type, and the module
  manifest's `main` says that its script passes the module to `defineModule()`.
- 612fc82: A module places its own window: `ctx.window.monitors()` lists the monitors, at the scale of the
  module's window, and `ctx.window.setBounds({ position, size })` moves and resizes it.
  `@qordia/protocol` has the `Monitor` and `Rect` types, and `wholePosition` and `wholeSize`, which
  round a page's pixels as the runtime takes them. The intent resolver opens in the middle of the
  primary monitor.
- 612fc82: A module's window without a frame may be as small as 32 by 32, so a bar or a one-line toast fits:
  `ctx.window.setBounds()` and the module manifest's `window` take sizes from there. An app's
  window is still at least 200 by 150.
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
- 612fc82: Apps and modules show the user notifications with `notifications.create`, whose buttons raise FDC3
  intents with the notification's metadata. The module granted `notifications.manage` first shows
  them, with `ctx.notifications.onCreated`; without one, the operating system does. A test desk lists
  the operating system's in `desk.systemNotifications`.
- 612fc82: Modules read and set the settings they declare.
  
  - `@qordia/module`: `ctx.settings.get(name)` gives the user's value, else the desk's, else the
    default; `ctx.settings.set(name, value)` sets the user's, and `null` takes it back;
    `ctx.settings.onChange(name, handler)` hears each new value, also one set on another computer.
  - `@qordia/protocol`: the `SettingChanged` type, and `setting.changed` in `DeskEvent`. A module
    manifest's setting `default` and `enum` are typed as strings, numbers or booleans, not objects.
  - The runtime keeps each user's values with their other settings, which sync with the desk's
    state service.
  - A setting's name in `qordia-module.json` starts with a letter or digit and has at most 64
    characters; the desk leaves out a module that breaks this, with a fix.
- f622510: The messages of a desk's local bridge, for programs outside the desk: `WscpMessage`, the handshake
  that the draft FDC3 WebSocket Connection Protocol 1.0 defines, `QordiaMessage`, Qordia's own calls
  and events beside FDC3's, and `BridgeFile`, where a running desk's bridge listens.
  
  A `Choice` that the intent resolver is asked about may have a `program` (`ChoiceProgram`): a running
  program of an app of `type` `other`, with its place among its app's programs. The intent resolver
  shows it as a running program, not as a new window.
- f622510: `qordia extension pack` writes the npm packages of an extension whose program is a binary: one for
  each platform, which npm installs only on that platform, and the extension's own, which lists them
  as optional dependencies and names each binary in its `process.bin`. Its users install it with npm
  alone and never compile. See docs/bridge.md.
  
  The module manifest's schema names the six platforms a binary may be for, as the type
  `ProgramPlatform`, so an editor flags any other name in `process.bin`.
- 612fc82: `ctx.module.permissions` lists the permissions the module was granted. The dock shows its Sign out
  tile only when it was granted `auth.signOut`.
- 612fc82: A module's `window.onMonitorsChange(changed)` calls `changed` each time the monitors change and
  settle, within about a second, on every system: a monitor comes or goes, the resolution, the
  taskbar, another app bar or a strip a module keeps changes, or a bar moves to another edge.
  `DeskEvent` has the event, `monitors.changed`, which every module's pages hear. A test desk's
  `setMonitors(monitors)` changes its monitors and lets the change settle.
- 612fc82: A module granted the new `screen.reserve` permission can keep a strip along an edge of the primary
  monitor for its window while it shows, with `ctx.window.reserveEdge({ edge, thickness })`, so other
  windows maximise beside it. Only Windows keeps one. The dock's new `reserve` setting turns this on.

### Patch Changes

- 3fca3e1: The packages have keywords on npm, and link to their pages on qordia.app. The docs have a page on
  micro-frontends, which `qordia mcp` serves too.
- Updated dependencies [2676b7c]
- Updated dependencies [16539ab]
- Updated dependencies [7c4f5b8]
- Updated dependencies [63f70b0]
- Updated dependencies [3fca3e1]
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
  - @qordia/i18n@0.1.0
  - @qordia/protocol@0.1.0
  - @qordia/platform@0.1.0

## 0.1.0-rc.2

### Patch Changes

- Updated dependencies [83d9856]
- Updated dependencies [83d9856]
- Updated dependencies [3f8581a]
- Updated dependencies [540c9da]
- Updated dependencies [ccf8993]
- Updated dependencies [beb596d]
  - @qordia/protocol@0.1.0-rc.2
  - @qordia/platform@0.1.0-rc.2
  - @qordia/i18n@0.1.0-rc.2

## 0.1.0-rc.1

### Patch Changes

- Updated dependencies [e413f06]
  - @qordia/protocol@0.1.0-rc.1
  - @qordia/i18n@0.1.0-rc.1
  - @qordia/platform@0.1.0-rc.1

## 0.1.0-rc.0

### Minor Changes

- 612fc82: The dock signs the user out. On a desk users sign in to, its last tile shows a Sign out button,
  which signs them out, so pressing the tile by mistake closes nothing. It asks for `auth.signOut`.
  
  - `@qordia/module`: `ctx.auth.getSession()` answers the session now, or `null` on a desk users do
    not sign in to. It needs no permission. Exports the `ModuleAuth` and `SessionState` types.
  - The runtime, and so `@qordia/testing`: modules may call `get_session`, which answers `null` on a
    desk users do not sign in to, to the sign-in page too.
- c1b6d6c: `window.fdc3` is FDC3 3.0. "Coming from FDC3 2.x" in docs/fdc3.md lists what that removes, changes and
  adds.
  
  In `@qordia/react`, `useFdc3Context` now returns `{ context, metadata }`, and `useClearContext` is new.
  
  An app in the desk manifest may have an `fdc3Version`.
  
  Every package needs Node.js 22 or later.
- ebcd87a: `settings` in `@qordia/platform` and `ctx.deskSettings` in `@qordia/module` list every setting of
  the desk and the key of each command for the signed-in user, with where each comes from and whether
  machine policy locks it, and give the user's own values and keys or take them back. They need the
  permission `settings.manage`. `SettingValue` now comes from `@qordia/platform`; `@qordia/module`
  still exports it. `createDesk(manifest, { locked })` in `@qordia/testing` has machine policy lock
  the settings and keys it names as `LockedSettings` entries.
- ebcd87a: New package `@qordia/i18n`: `createStrings(chain, given, own)` looks each string up along a chain
  of locales, such as `fr-CA`, `fr`, `en`, fills its `{placeholders}`, picks its plural form with
  `Intl.PluralRules` and gives the direction its script runs in. `defineModule({ strings })` takes a
  module's own strings, English at least, and `ctx.strings` gives them in the user's locale, with
  those of the desk's theme and string packages over them; the page's `lang` and `dir` are set before
  `activate` runs. `runModule` resolves with what ends the page, which runs `deactivate`. The test
  desk takes `strings` and `locale`, and when the runtime loads a module's window again, as on a
  change of locale, it ends the page there and starts it again.
- ebcd87a: `ctx.strings.text` takes only the names of the module's English strings, so a misspelt name does
  not compile: `Strings`, `ModuleContext` and `ModuleDefinition` take the names as a type parameter,
  which `defineModule` infers from `strings.en`, so `strings` must have English (`OwnCatalogs`). A
  name with no string warns in the console. `ctx.strings.userLocale` is the user's own locale, the
  first of the chain, which dates and numbers follow, numbers in strings included, though the strings
  may be in another. `closeButton(label, onClose)` and the toast's `close` take the close button's
  name for screen readers from the caller. Qordia's own modules show every string in their code
  through their catalogs, so a string package translates it; they write times and numbers as the
  user's locale does, and lay out right to left for a locale whose script runs so.
- ebcd87a: `theme` gives the desk's look: `get()`, `onChange(handler)` for each new look, and `setMode(mode)`
  for the user's mode, which rejects with `permission_denied` when machine policy locks it. Modules
  have it as `ctx.theme`, and React as `useTheme()`. The platform also exports `ThemeState`,
  `ThemeMode` and `ModeChoice`. A test desk's `setSystemLook({ dark, highContrast, reducedMotion })`
  says what its system asks for, and every page hears of the look that follows.
- ebcd87a: A module's setting may declare `"scope": "machine"`, so a user's value of it stays on the computer
  they set it on rather than following them to their others. The dock's `position` and `reserve`
  are such settings now, as each computer's screens may differ; a value a user gave them before
  stays behind with their other settings, so the dock takes the desk's until they set it again.
- ebcd87a: Modules may show some screens of the desk in place of the runtime's own: `contributes.slots`
  names `sign-in`, `splash` or `empty-workspace`, and the first module in the desk's order that
  fills one shows it. The new permission `auth.signIn`, for modules only, lets the module in the
  `sign-in` slot sign the user in with `ctx.auth.signIn()` and `ctx.auth.cancelSignIn()`.
  `ModuleInfo.slot` names the slot a page shows, when the desk opened it for `sign-in` or `splash`.
- ebcd87a: `@qordia/ui-kit` takes its look from the desk's theme tokens, such as `--q-color-border`, in
  place of the variables it read before (`--q-text`, `--q-surface`, `--q-border`, `--q-accent`,
  `--q-hover`, `--q-radius` and `--q-font`), which a page that set them must rename.
  `tokenVar(token)` gives a token's CSS value, with the kit's fallback. A module page's root element has
  `data-q-backdrop` while the theme shows a backdrop behind module windows, and the kit then leaves
  the page's background clear. `theme.subscribe(handler)` calls back with the look now and each new
  one.
- 534e734: `workspaces.publish(name, { role })` gives the team a copy of one of the user's own workspaces, for everyone
  or for one role, and `unpublish` takes it back. Both need the new permission `workspaces.publish`, and
  the user one of the roles in the manifest's `auth.roles.admins`. The audit event
  `workspace.published` is now recorded, with the role.
- e4c2b08: Qordia's modules meet WCAG 2.2 AA as far as axe and the keyboard show. The dock shows each channel's number
  in its colour, on buttons big enough to press, and its command gives it the keyboard. The launcher says how
  many results there are, and notifications are announced to screen readers. The keyboard focus and the picked
  tab show in contrast themes, and the notification history's header no longer covers what has the keyboard.
  `adoptKit` draws a ring around whatever has the focus, and a module's page has the module's title. Windows
  with a title bar zoom with Ctrl and the mouse wheel, + or -, on Windows. An app with `theme.inject` `off` no
  longer starts in the desk's colour scheme for a moment. See `docs/accessibility.md`.
- 612fc82: A channel picker puts app windows on user channels, and windows say which channel they are on.
  
  - `@qordia/platform`: `channels.join(instanceId, channelId)` with the `channels.manage` permission,
    and `windows.apps()`, the desk's apps as FDC3 `AppMetadata`, with `apps.launch`. `WindowInfo.channel` is the user channel of the
    window's app, or `null`, and the `window.channelChanged` event tells when it changes.
  - `@qordia/module`: `ctx.channels`, the same `join`.
  - `@qordia/protocol`: `WindowInfo.channel` and `window.channelChanged`.
- 612fc82: Modules run each other's commands and see the desk's dock items.
  
  - `@qordia/module`: `ctx.commands.handle(id, handler)` handles one of the module's own commands,
    `ctx.commands.execute(id)` runs any module's, and `ctx.commands.list()` lists them all.
    `ctx.dock.items()` lists the dock items, with their icons as `data:` URLs.
  - `@qordia/protocol`: the `CommandInfo`, `DockItemInfo` and `CommandRun` types, and `command.run`
    in `DeskEvent`. A module manifest's dock item icon must be an SVG, PNG, WebP or ICO image.
  - `@qordia/testing`: modules on the test desk use commands and dock items too; dock items there
    have no icons.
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
- 612fc82: A desk started with `--dev` can be inspected. `ctx.inspector.snapshot()` answers a module granted
  `desk.inspect` with the desk as it is: its app windows, its modules and those left out, its FDC3
  channels with their latest contexts, each instance's listeners, and what happened lately, such as
  FDC3 messages, connections and events. On any other desk it rejects with `permission_denied`. `createDesk(manifest, { dev: true })` starts a test desk the same way.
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
- 612fc82: Modules granted `broadcasts.intercept` see each app's broadcast before it is delivered, with
  `ctx.interceptors.handle(id, handler)`, and may block it: the app then gets `AccessDenied`. While
  an interceptor listens, the desk holds each broadcast for its interceptors, in order, each for at
  most a second; a handler that fails or is slow lets the broadcast through, and after three
  timeouts in a row the interceptor is not asked until the module handles it again. Adds the
  `listen_interceptor` and `answer_interceptor` commands and the `interception.requested` event.
- 612fc82: `@qordia/module` writes modules: `defineModule()` runs a module's code in its window, with a
  context of its own: the module, its `window.fdc3`, its window, the desk's app windows, events and
  workspaces, and signing out. `@qordia/protocol` has the `ModuleInfo` type, and the module
  manifest's `main` says that its script passes the module to `defineModule()`.
- 612fc82: A module places its own window: `ctx.window.monitors()` lists the monitors, at the scale of the
  module's window, and `ctx.window.setBounds({ position, size })` moves and resizes it.
  `@qordia/protocol` has the `Monitor` and `Rect` types, and `wholePosition` and `wholeSize`, which
  round a page's pixels as the runtime takes them. The intent resolver opens in the middle of the
  primary monitor.
- 612fc82: A module's window without a frame may be as small as 32 by 32, so a bar or a one-line toast fits:
  `ctx.window.setBounds()` and the module manifest's `window` take sizes from there. An app's
  window is still at least 200 by 150.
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
- 612fc82: Apps and modules show the user notifications with `notifications.create`, whose buttons raise FDC3
  intents with the notification's metadata. The module granted `notifications.manage` first shows
  them, with `ctx.notifications.onCreated`; without one, the operating system does. A test desk lists
  the operating system's in `desk.systemNotifications`.
- 612fc82: Modules read and set the settings they declare.
  
  - `@qordia/module`: `ctx.settings.get(name)` gives the user's value, else the desk's, else the
    default; `ctx.settings.set(name, value)` sets the user's, and `null` takes it back;
    `ctx.settings.onChange(name, handler)` hears each new value, also one set on another computer.
  - `@qordia/protocol`: the `SettingChanged` type, and `setting.changed` in `DeskEvent`. A module
    manifest's setting `default` and `enum` are typed as strings, numbers or booleans, not objects.
  - The runtime keeps each user's values with their other settings, which sync with the desk's
    state service.
  - A setting's name in `qordia-module.json` starts with a letter or digit and has at most 64
    characters; the desk leaves out a module that breaks this, with a fix.
- f622510: The messages of a desk's local bridge, for programs outside the desk: `WscpMessage`, the handshake
  that the draft FDC3 WebSocket Connection Protocol 1.0 defines, `QordiaMessage`, Qordia's own calls
  and events beside FDC3's, and `BridgeFile`, where a running desk's bridge listens.
  
  A `Choice` that the intent resolver is asked about may have a `program` (`ChoiceProgram`): a running
  program of an app of `type` `other`, with its place among its app's programs. The intent resolver
  shows it as a running program, not as a new window.
- f622510: `qordia extension pack` writes the npm packages of an extension whose program is a binary: one for
  each platform, which npm installs only on that platform, and the extension's own, which lists them
  as optional dependencies and names each binary in its `process.bin`. Its users install it with npm
  alone and never compile. See docs/bridge.md.
  
  The module manifest's schema names the six platforms a binary may be for, as the type
  `ProgramPlatform`, so an editor flags any other name in `process.bin`.
- 612fc82: `ctx.module.permissions` lists the permissions the module was granted. The dock shows its Sign out
  tile only when it was granted `auth.signOut`.
- 612fc82: A module's `window.onMonitorsChange(changed)` calls `changed` each time the monitors change and
  settle, within about a second, on every system: a monitor comes or goes, the resolution, the
  taskbar, another app bar or a strip a module keeps changes, or a bar moves to another edge.
  `DeskEvent` has the event, `monitors.changed`, which every module's pages hear. A test desk's
  `setMonitors(monitors)` changes its monitors and lets the change settle.
- 612fc82: A module granted the new `screen.reserve` permission can keep a strip along an edge of the primary
  monitor for its window while it shows, with `ctx.window.reserveEdge({ edge, thickness })`, so other
  windows maximise beside it. Only Windows keeps one. The dock's new `reserve` setting turns this on.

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
  - @qordia/platform@0.1.0-rc.0
  - @qordia/protocol@0.1.0-rc.0
  - @qordia/i18n@0.1.0-rc.0
