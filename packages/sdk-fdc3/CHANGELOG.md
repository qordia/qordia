# @qordia/sdk-fdc3

## 0.1.0

### Minor Changes

- 3f8581a: Agents may change things on the desk once its user agrees: open an app, share a context, raise an
  intent, arrange windows, save or open a workspace, and show a notification. The desk asks in a window
  of its own, which no app, module or program can answer, and anything but a yes is a no. A window that
  an agent changed says so, and the tray lists what each agent did and stops it. Machine policy can
  have reads ask too (`AgentApprovals`) and take "Allow until sign-out" away (`AgentStandingGrants`).
  In tests, `createDesk` takes `approve`, which answers as the user would. See `docs/agents.md`.
- c1b6d6c: `window.fdc3` is FDC3 3.0. "Coming from FDC3 2.x" in docs/fdc3.md lists what that removes, changes and
  adds.
  
  In `@qordia/react`, `useFdc3Context` now returns `{ context, metadata }`, and `useClearContext` is new.
  
  An app in the desk manifest may have an `fdc3Version`.
  
  Every package needs Node.js 22 or later.
- ebcd87a: An app's pages get the desk's theme: every token as a CSS custom property, such as
  `--q-color-surface`, in the cascade layer `qordia.theme`, kept current as the mode changes. An app
  whose manifest entry sets `theme.inject` to `off` (`AppTheme`) gets none. `ThemeState.variables`
  holds the same tokens by custom property. Every window's title bar follows the mode the desk shows.
- ebcd87a: A themed page gets the theme's fonts: each as a font face under a family of its own, the theme's
  family then the theme's id, such as `Acme Sans (acme.brand)`, which the desk's font tokens and
  their `--q-*` custom properties name before the theme's family. An app's own faces of the theme's
  family never change. An app whose manifest entry sets `theme.inject` to `off` gets none.
- e6a1574: The desk manifest reads each app's `interop.intents.listensFor`: the intents it handles, the
  context types each accepts, and their optional `resultType` and `displayName`.
  
  `@qordia/sdk-fdc3` builds a standard FDC3 2.2 `DesktopAgent`: `createDesktopAgent(messaging,
  chooseIntent)` puts the FINOS reference proxy over `QordiaMessaging`, which carries the FDC3
  Desktop Agent Communication Protocol over any transport, and asks `chooseIntent` when the user
  must pick the app for an intent.
  
  `@qordia/testing` runs apps against the real Qordia desktop agent, compiled to WebAssembly, with
  no shell: `createDesk(manifest)` takes a desk manifest, and `desk.connect(appId)` returns that
  app's connected `DesktopAgent`. The agent answers `getInfo`, event listeners, every channel
  call (user, app and private channels), the app calls (`open`, `findInstances`,
  `getAppMetadata`) and every intent call (`addIntentListener`, `findIntent`,
  `findIntentsByContext`, `raiseIntent`, `raiseIntentForContext` and their results).
  
  `createDesk(manifest, { onLaunch, chooseIntent })` takes two optional hooks. `onLaunch` hands
  the test each app instance the agent starts, already connected, so it can add the listeners the
  real app would. `chooseIntent` picks the app or instance when the agent leaves the choice to the
  user. Without it the user cancels, so a raise that needs a choice rejects with
  `UserCancelledResolution`.
  
  `@qordia/protocol` adds the client for the runtime's IPC: `invoke(command, args)` and
  `channel(onMessage)`. See docs/fdc3.md.
- 1b11dcb: `@qordia/platform` opens, moves, resizes, focuses, closes and lists windows (`windows`), follows
  what happens to them (`windows.onEvent` and `events`), and reads the app's manifest entry
  (`app.getManifest`). Every failure is a `QordiaError` with a `code` to act on.
  
  `@qordia/react` has `useFdc3Context`, `useIntentListener`, `useUserChannel` and `useWindow`.
  
  `desk.connect(appId)` in `@qordia/testing` now returns the app's platform API with its
  `DesktopAgent` as `fdc3`, instead of the `DesktopAgent` alone, as does `onLaunch`. Its `install()`
  makes the test's page that app's, for testing components.
  
  `@qordia/protocol` no longer exports `invoke` and `channel`. Pages reach the runtime through the
  `connection` the runtime gives them, so apps bundle no Tauri code.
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
- f622510: `@qordia/node`, a Node.js program's place on a running desk: `connect({ appId })` finds the desk and
  joins it as one of its apps of `type` `other`, and gives the program standard FDC3 3.0, the desk's
  state and the user's tokens, with the platform SDK's `QordiaError`. It joins the desk again after a
  drop, with its channels and listeners. See `docs/node.md`.
  
  `QordiaMessaging.resubscribe()` subscribes the FDC3 proxy's listeners again over a new connection
  to the desktop agent, and `EXCHANGE_TIMEOUT_MS` is how long a request waits for its answer.

### Patch Changes

- 3fca3e1: The packages have keywords on npm, and link to their pages on qordia.app. The docs have a page on
  micro-frontends, which `qordia mcp` serves too.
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

- c1b6d6c: `window.fdc3` is FDC3 3.0. "Coming from FDC3 2.x" in docs/fdc3.md lists what that removes, changes and
  adds.
  
  In `@qordia/react`, `useFdc3Context` now returns `{ context, metadata }`, and `useClearContext` is new.
  
  An app in the desk manifest may have an `fdc3Version`.
  
  Every package needs Node.js 22 or later.
- ebcd87a: An app's pages get the desk's theme: every token as a CSS custom property, such as
  `--q-color-surface`, in the cascade layer `qordia.theme`, kept current as the mode changes. An app
  whose manifest entry sets `theme.inject` to `off` (`AppTheme`) gets none. `ThemeState.variables`
  holds the same tokens by custom property. Every window's title bar follows the mode the desk shows.
- ebcd87a: A themed page gets the theme's fonts: each as a font face under a family of its own, the theme's
  family then the theme's id, such as `Acme Sans (acme.brand)`, which the desk's font tokens and
  their `--q-*` custom properties name before the theme's family. An app's own faces of the theme's
  family never change. An app whose manifest entry sets `theme.inject` to `off` gets none.
- e6a1574: The desk manifest reads each app's `interop.intents.listensFor`: the intents it handles, the
  context types each accepts, and their optional `resultType` and `displayName`.
  
  `@qordia/sdk-fdc3` builds a standard FDC3 2.2 `DesktopAgent`: `createDesktopAgent(messaging,
  chooseIntent)` puts the FINOS reference proxy over `QordiaMessaging`, which carries the FDC3
  Desktop Agent Communication Protocol over any transport, and asks `chooseIntent` when the user
  must pick the app for an intent.
  
  `@qordia/testing` runs apps against the real Qordia desktop agent, compiled to WebAssembly, with
  no shell: `createDesk(manifest)` takes a desk manifest, and `desk.connect(appId)` returns that
  app's connected `DesktopAgent`. The agent answers `getInfo`, event listeners, every channel
  call (user, app and private channels), the app calls (`open`, `findInstances`,
  `getAppMetadata`) and every intent call (`addIntentListener`, `findIntent`,
  `findIntentsByContext`, `raiseIntent`, `raiseIntentForContext` and their results).
  
  `createDesk(manifest, { onLaunch, chooseIntent })` takes two optional hooks. `onLaunch` hands
  the test each app instance the agent starts, already connected, so it can add the listeners the
  real app would. `chooseIntent` picks the app or instance when the agent leaves the choice to the
  user. Without it the user cancels, so a raise that needs a choice rejects with
  `UserCancelledResolution`.
  
  `@qordia/protocol` adds the client for the runtime's IPC: `invoke(command, args)` and
  `channel(onMessage)`. See docs/fdc3.md.
- 1b11dcb: `@qordia/platform` opens, moves, resizes, focuses, closes and lists windows (`windows`), follows
  what happens to them (`windows.onEvent` and `events`), and reads the app's manifest entry
  (`app.getManifest`). Every failure is a `QordiaError` with a `code` to act on.
  
  `@qordia/react` has `useFdc3Context`, `useIntentListener`, `useUserChannel` and `useWindow`.
  
  `desk.connect(appId)` in `@qordia/testing` now returns the app's platform API with its
  `DesktopAgent` as `fdc3`, instead of the `DesktopAgent` alone, as does `onLaunch`. Its `install()`
  makes the test's page that app's, for testing components.
  
  `@qordia/protocol` no longer exports `invoke` and `channel`. Pages reach the runtime through the
  `connection` the runtime gives them, so apps bundle no Tauri code.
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
- f622510: `@qordia/node`, a Node.js program's place on a running desk: `connect({ appId })` finds the desk and
  joins it as one of its apps of `type` `other`, and gives the program standard FDC3 3.0, the desk's
  state and the user's tokens, with the platform SDK's `QordiaError`. It joins the desk again after a
  drop, with its channels and listeners. See `docs/node.md`.
  
  `QordiaMessaging.resubscribe()` subscribes the FDC3 proxy's listeners again over a new connection
  to the desktop agent, and `EXCHANGE_TIMEOUT_MS` is how long a request waits for its answer.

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
