# @qordia/platform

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
- 63f70b0: A model's endpoint in `agents.endpoints` can say which model agents ask for there and which API it has:
  `"model": { "name": "claude-opus-5-6", "api": "anthropic-messages" }`. `gateway.endpoints()` gives it to
  the agent. `qordia add agent` writes it, and the agents it writes read it, so another model of the same
  provider is a change of the manifest and not of code.
- 022a552: `windows.hide` and `windows.show` take a window off the screen and the taskbar while its page runs on, and bring
  it back without taking the keyboard. `windows.focus` shows a hidden window too. An app may hide its own windows,
  and with `windows.manage` those of others. See `docs/platform.md`.
- 022a552: `windows.open(appId, { route })` opens an app at one of its own addresses, such as `/orders/5` or `#/orders`,
  and saved layouts bring the window back there. A route stays on the app's scheme, host and port. For another
  app's an app needs `windows.manage`, and agents may not use it. See `docs/platform.md`.
- b260c5b: Apps snap windows together from their code, on Windows: `windows.snap` and `windows.unsnap`, a window that
  opens snapped to another with `windows.open(appId, { snapTo })`, and `windows.move(..., { group: true })`,
  which moves a window with its group. An app needs control of the windows that it moves. Agents may not use
  them.
- b260c5b: On Windows, app windows meet each other's edges as the user drags or resizes them, and then stay together:
  they move, minimise and come back as one, and the edge they share resizes both. Dragging a window with
  Ctrl held takes it out. The menu of each window, which opens with Alt+Space, does both without a mouse. A
  desk's layouts keep its groups.
  
  Windows snap by default. A desk sets `windows.snap` and `windows.snapDistance` in its manifest, a user the
  settings `qordia.desk.snapWindows` and `qordia.desk.snapDistance`, and machine policy can lock both. A
  runtime older than this one does not open a desk whose manifest has `windows`.
  
  `WindowInfo.snapped` lists the windows that a window is snapped to, and the event `window.arranged` tells
  when they change. See `docs/windows.md`.
- 2676b7c: On Windows, app windows share one window as its tabs. The user drops a window on the title bar of another,
  drags tabs along, out and into other windows, and does all of it from the keyboard and from menus too. A page
  is not loaded again as it moves, and one behind another tab still hears what others send it. A desk's layouts
  keep its tabs.
  
  Windows can have tabs by default. A desk sets `windows.tabs`, `tabIcons`, `tabCloseButtons` and `tabChannels`
  in its manifest, a user the settings `qordia.desk.tabs` and its like, and machine policy can lock them.
  
  Apps do it from their code with `windows.tab`, `windows.untab` and `windows.open(appId, { tabWith })`.
  `WindowInfo.tabs` lists the windows that share one, and `WindowInfo.shown` says whether a window is in front.
  Agents may not use the calls. See `docs/windows.md`.
- b260c5b: Apps minimise, maximise and restore windows: `windows.minimize`, `windows.maximize` and
  `windows.restore`, for their own windows, or for every app's with `windows.manage`. `WindowInfo.state` says
  how a window is, and the event `window.stateChanged` tells when that changes. Agents may not use them.
- 83d9856: An app can be an agent, which a language model drives: its entry in the manifest gets an `agent`
  section with the tools it may use, and apps mark the intents that agents may use as tools. An agent
  lists and uses its tools with `agent` of `@qordia/platform` and `desk.agent` of `@qordia/node`. It
  gets only the contexts its entry declares, whichever API it calls.
  Each tool says what it takes and what it answers, as JSON Schemas. Each use of one has an audit
  record, with the trace id that the agent gives the call. See `docs/agents.md`.
- 3f8581a: Agents may change things on the desk once its user agrees: open an app, share a context, raise an
  intent, arrange windows, save or open a workspace, and show a notification. The desk asks in a window
  of its own, which no app, module or program can answer, and anything but a yes is a no. A window that
  an agent changed says so, and the tray lists what each agent did and stops it. Machine policy can
  have reads ask too (`AgentApprovals`) and take "Allow until sign-out" away (`AgentStandingGrants`).
  In tests, `createDesk` takes `approve`, which answers as the user would. See `docs/agents.md`.
- 540c9da: A desk asks its user before it lets in an agent that runs outside it, on `@qordia/node` or the bridge,
  and names the program that the agent runs in. `connect` resolves once they agree, and rejects with
  `permission_denied` if they do not. The new `connectAgent` asks nobody until the agent is first used. A
  desk without windows still lets agents in, where they can only read.
  
  `agent.call` takes a `signal`, which gives up on a call, and on asking the user about it.
- ccf8993: An agent asks models, and MCP servers outside the desk, through the desk: `gateway.fetch` of
  `@qordia/platform`, and `desk.gateway` of `@qordia/node`, is a `fetch` to give to a provider's SDK.
  The manifest's `agents.endpoints` names what agents may reach, and the desk signs in there with a key
  or a token that no page or program gets. The user approves the tools of a server as they do the desk's
  own, and each call has an audit record, with the tokens that a model used. `qordia key set` and
  `qordia key remove` keep the keys, and `createDesk` of `@qordia/testing` takes `endpoints`, which answers
  for the servers. Machine policy narrows what desks may name with `AllowedAgentEndpoints`. See
  `docs/gateway.md`.
- 70eed3f: `@qordia/agent` gives a desk's agent its tools, for whichever agent loop it runs. `deskTools` has the
  desk's own, `mcpClient` those of an MCP server that the manifest lists, and `aiTools`, in
  `@qordia/agent/ai-sdk`, gives both to the AI SDK. When a server changes what it says of a tool,
  `mcpClient` asks the person before a model sees it, and calls the tool only once they said yes.
  `gateway.endpoints()` lists the models and MCP servers that the agent may call. In `@qordia/testing`,
  `scriptedModel` stands in for a model, `mcpClientOf`, in `@qordia/testing/mcp`, is an MCP client of a
  test desk, and `desk.connect` also joins an app of `type` `other`, as its program would. See
  `docs/write-an-agent.md`.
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
- ebcd87a: `theme` gives the desk's look: `get()`, `onChange(handler)` for each new look, and `setMode(mode)`
  for the user's mode, which rejects with `permission_denied` when machine policy locks it. Modules
  have it as `ctx.theme`, and React as `useTheme()`. The platform also exports `ThemeState`,
  `ThemeMode` and `ModeChoice`. A test desk's `setSystemLook({ dark, highContrast, reducedMotion })`
  says what its system asks for, and every page hears of the look that follows.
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
- 1b11dcb: `@qordia/platform` opens, moves, resizes, focuses, closes and lists windows (`windows`), follows
  what happens to them (`windows.onEvent` and `events`), and reads the app's manifest entry
  (`app.getManifest`). Every failure is a `QordiaError` with a `code` to act on.
  
  `@qordia/react` has `useFdc3Context`, `useIntentListener`, `useUserChannel` and `useWindow`.
  
  `desk.connect(appId)` in `@qordia/testing` now returns the app's platform API with its
  `DesktopAgent` as `fdc3`, instead of the `DesktopAgent` alone, as does `onLaunch`. Its `install()`
  makes the test's page that app's, for testing components.
  
  `@qordia/protocol` no longer exports `invoke` and `channel`. Pages reach the runtime through the
  `connection` the runtime gives them, so apps bundle no Tauri code.
- 8ffb62a: Users sign in to a desk whose manifest has an `auth` section, and apps get access tokens with
  `auth.getToken`. `auth.getUser`, `signOut`, `onSignOut` and `onSessionChange` tell and change who is
  signed in. The `auth` section takes a `redirectUri` and a `session` policy, the `auth.signOut`
  permission lets an app sign the user out, and errors have the code `unauthenticated`.
- 454016f: Apps keep state on the desk with `state.get`, `set`, `delete` and `subscribe`. With the `state.shared`
  permission they share it. The desk opens with the windows it had, and `workspaces` saves and restores
  them by name. `app.onSaveState` and `getSavedState` keep state for each window. The manifest's `state`
  section changed: `state.remote` replaces `state.url`.
- 612fc82: A channel picker puts app windows on user channels, and windows say which channel they are on.
  
  - `@qordia/platform`: `channels.join(instanceId, channelId)` with the `channels.manage` permission,
    and `windows.apps()`, the desk's apps as FDC3 `AppMetadata`, with `apps.launch`. `WindowInfo.channel` is the user channel of the
    window's app, or `null`, and the `window.channelChanged` event tells when it changes.
  - `@qordia/module`: `ctx.channels`, the same `join`.
  - `@qordia/protocol`: `WindowInfo.channel` and `window.channelChanged`.
- 612fc82: Apps and modules show the user notifications with `notifications.create`, whose buttons raise FDC3
  intents with the notification's metadata. The module granted `notifications.manage` first shows
  them, with `ctx.notifications.onCreated`; without one, the operating system does. A test desk lists
  the operating system's in `desk.systemNotifications`.

### Patch Changes

- 3fca3e1: The packages have keywords on npm, and link to their pages on qordia.app. The docs have a page on
  micro-frontends, which `qordia mcp` serves too.
- f622510: An app in the platform manifest may be of `type` `other`: a program that runs outside the desk, such
  as a Node.js service, and joins it over the local bridge. Its `details` is `{}`, and it gives none
  of `window`, `session`, `protection` and `theme`. The desk never starts one: `open` and
  `windows.open` refuse it, `windows.apps()` leaves it out, and other apps find it and raise its
  intents only while it runs. `AppDetails` is now one type, whose `url` only a web app gives.
  
  `Policy` has `BridgeEnabled`: when false, desks open no local bridge and start none of their
  extensions (see `docs/policy.md`).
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

- 83d9856: An app can be an agent, which a language model drives: its entry in the manifest gets an `agent`
  section with the tools it may use, and apps mark the intents that agents may use as tools. An agent
  lists and uses its tools with `agent` of `@qordia/platform` and `desk.agent` of `@qordia/node`. It
  gets only the contexts its entry declares, whichever API it calls.
  Each tool says what it takes and what it answers, as JSON Schemas. Each use of one has an audit
  record, with the trace id that the agent gives the call. See `docs/agents.md`.
- 3f8581a: Agents may change things on the desk once its user agrees: open an app, share a context, raise an
  intent, arrange windows, save or open a workspace, and show a notification. The desk asks in a window
  of its own, which no app, module or program can answer, and anything but a yes is a no. A window that
  an agent changed says so, and the tray lists what each agent did and stops it. Machine policy can
  have reads ask too (`AgentApprovals`) and take "Allow until sign-out" away (`AgentStandingGrants`).
  In tests, `createDesk` takes `approve`, which answers as the user would. See `docs/agents.md`.
- 540c9da: A desk asks its user before it lets in an agent that runs outside it, on `@qordia/node` or the bridge,
  and names the program that the agent runs in. `connect` resolves once they agree, and rejects with
  `permission_denied` if they do not. The new `connectAgent` asks nobody until the agent is first used. A
  desk without windows still lets agents in, where they can only read.
  
  `agent.call` takes a `signal`, which gives up on a call, and on asking the user about it.
- ccf8993: An agent asks models, and MCP servers outside the desk, through the desk: `gateway.fetch` of
  `@qordia/platform`, and `desk.gateway` of `@qordia/node`, is a `fetch` to give to a provider's SDK.
  The manifest's `agents.endpoints` names what agents may reach, and the desk signs in there with a key
  or a token that no page or program gets. The user approves the tools of a server as they do the desk's
  own, and each call has an audit record, with the tokens that a model used. `qordia key set` and
  `qordia key remove` keep the keys, and `createDesk` of `@qordia/testing` takes `endpoints`, which answers
  for the servers. Machine policy narrows what desks may name with `AllowedAgentEndpoints`. See
  `docs/gateway.md`.
- beb596d: `@qordia/agent` gives a desk's agent its tools, for whichever agent loop it runs. `deskTools` has the
  desk's own, `mcpClient` those of an MCP server that the manifest lists, and `aiTools`, in
  `@qordia/agent/ai-sdk`, gives both to the AI SDK. When a server changes what it says of a tool,
  `mcpClient` asks the person before a model sees it, and calls the tool only once they said yes.
  `gateway.endpoints()` lists the models and MCP servers that the agent may call. In `@qordia/testing`,
  `scriptedModel` stands in for a model, `mcpClientOf`, in `@qordia/testing/mcp`, is an MCP client of a
  test desk, and `desk.connect` also joins an app of `type` `other`, as its program would. See
  `docs/write-an-agent.md`.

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
- ebcd87a: `settings` in `@qordia/platform` and `ctx.deskSettings` in `@qordia/module` list every setting of
  the desk and the key of each command for the signed-in user, with where each comes from and whether
  machine policy locks it, and give the user's own values and keys or take them back. They need the
  permission `settings.manage`. `SettingValue` now comes from `@qordia/platform`; `@qordia/module`
  still exports it. `createDesk(manifest, { locked })` in `@qordia/testing` has machine policy lock
  the settings and keys it names as `LockedSettings` entries.
- ebcd87a: `theme` gives the desk's look: `get()`, `onChange(handler)` for each new look, and `setMode(mode)`
  for the user's mode, which rejects with `permission_denied` when machine policy locks it. Modules
  have it as `ctx.theme`, and React as `useTheme()`. The platform also exports `ThemeState`,
  `ThemeMode` and `ModeChoice`. A test desk's `setSystemLook({ dark, highContrast, reducedMotion })`
  says what its system asks for, and every page hears of the look that follows.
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
- 1b11dcb: `@qordia/platform` opens, moves, resizes, focuses, closes and lists windows (`windows`), follows
  what happens to them (`windows.onEvent` and `events`), and reads the app's manifest entry
  (`app.getManifest`). Every failure is a `QordiaError` with a `code` to act on.
  
  `@qordia/react` has `useFdc3Context`, `useIntentListener`, `useUserChannel` and `useWindow`.
  
  `desk.connect(appId)` in `@qordia/testing` now returns the app's platform API with its
  `DesktopAgent` as `fdc3`, instead of the `DesktopAgent` alone, as does `onLaunch`. Its `install()`
  makes the test's page that app's, for testing components.
  
  `@qordia/protocol` no longer exports `invoke` and `channel`. Pages reach the runtime through the
  `connection` the runtime gives them, so apps bundle no Tauri code.
- 8ffb62a: Users sign in to a desk whose manifest has an `auth` section, and apps get access tokens with
  `auth.getToken`. `auth.getUser`, `signOut`, `onSignOut` and `onSessionChange` tell and change who is
  signed in. The `auth` section takes a `redirectUri` and a `session` policy, the `auth.signOut`
  permission lets an app sign the user out, and errors have the code `unauthenticated`.
- 454016f: Apps keep state on the desk with `state.get`, `set`, `delete` and `subscribe`. With the `state.shared`
  permission they share it. The desk opens with the windows it had, and `workspaces` saves and restores
  them by name. `app.onSaveState` and `getSavedState` keep state for each window. The manifest's `state`
  section changed: `state.remote` replaces `state.url`.
- 612fc82: A channel picker puts app windows on user channels, and windows say which channel they are on.
  
  - `@qordia/platform`: `channels.join(instanceId, channelId)` with the `channels.manage` permission,
    and `windows.apps()`, the desk's apps as FDC3 `AppMetadata`, with `apps.launch`. `WindowInfo.channel` is the user channel of the
    window's app, or `null`, and the `window.channelChanged` event tells when it changes.
  - `@qordia/module`: `ctx.channels`, the same `join`.
  - `@qordia/protocol`: `WindowInfo.channel` and `window.channelChanged`.
- 612fc82: Apps and modules show the user notifications with `notifications.create`, whose buttons raise FDC3
  intents with the notification's metadata. The module granted `notifications.manage` first shows
  them, with `ctx.notifications.onCreated`; without one, the operating system does. A test desk lists
  the operating system's in `desk.systemNotifications`.

### Patch Changes

- f622510: An app in the platform manifest may be of `type` `other`: a program that runs outside the desk, such
  as a Node.js service, and joins it over the local bridge. Its `details` is `{}`, and it gives none
  of `window`, `session`, `protection` and `theme`. The desk never starts one: `open` and
  `windows.open` refuse it, `windows.apps()` leaves it out, and other apps find it and raise its
  intents only while it runs. `AppDetails` is now one type, whose `url` only a web app gives.
  
  `Policy` has `BridgeEnabled`: when false, desks open no local bridge and start none of their
  extensions (see `docs/policy.md`).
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
