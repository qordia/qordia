# @qordia/intent-resolver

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
- e4c2b08: Qordia's modules meet WCAG 2.2 AA as far as axe and the keyboard show. The dock shows each channel's number
  in its colour, on buttons big enough to press, and its command gives it the keyboard. The launcher says how
  many results there are, and notifications are announced to screen readers. The keyboard focus and the picked
  tab show in contrast themes, and the notification history's header no longer covers what has the keyboard.
  `adoptKit` draws a ring around whatever has the focus, and a module's page has the module's title. Windows
  with a title bar zoom with Ctrl and the mouse wheel, + or -, on Windows. An app with `theme.inject` `off` no
  longer starts in the desk's colour scheme for a moment. See `docs/accessibility.md`.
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

### Patch Changes

- 612fc82: A module places its own window: `ctx.window.monitors()` lists the monitors, at the scale of the
  module's window, and `ctx.window.setBounds({ position, size })` moves and resizes it.
  `@qordia/protocol` has the `Monitor` and `Rect` types, and `wholePosition` and `wholeSize`, which
  round a page's pixels as the runtime takes them. The intent resolver opens in the middle of the
  primary monitor.
- f622510: The messages of a desk's local bridge, for programs outside the desk: `WscpMessage`, the handshake
  that the draft FDC3 WebSocket Connection Protocol 1.0 defines, `QordiaMessage`, Qordia's own calls
  and events beside FDC3's, and `BridgeFile`, where a running desk's bridge listens.
  
  A `Choice` that the intent resolver is asked about may have a `program` (`ChoiceProgram`): a running
  program of an app of `type` `other`, with its place among its app's programs. The intent resolver
  shows it as a running program, not as a new window.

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

### Patch Changes

- 612fc82: A module places its own window: `ctx.window.monitors()` lists the monitors, at the scale of the
  module's window, and `ctx.window.setBounds({ position, size })` moves and resizes it.
  `@qordia/protocol` has the `Monitor` and `Rect` types, and `wholePosition` and `wholeSize`, which
  round a page's pixels as the runtime takes them. The intent resolver opens in the middle of the
  primary monitor.
- f622510: The messages of a desk's local bridge, for programs outside the desk: `WscpMessage`, the handshake
  that the draft FDC3 WebSocket Connection Protocol 1.0 defines, `QordiaMessage`, Qordia's own calls
  and events beside FDC3's, and `BridgeFile`, where a running desk's bridge listens.
  
  A `Choice` that the intent resolver is asked about may have a `program` (`ChoiceProgram`): a running
  program of an app of `type` `other`, with its place among its app's programs. The intent resolver
  shows it as a running program, not as a new window.
