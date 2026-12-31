# @qordia/testing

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
- 63f70b0: A model's endpoint in `agents.endpoints` can say which model agents ask for there and which API it has:
  `"model": { "name": "claude-opus-5-6", "api": "anthropic-messages" }`. `gateway.endpoints()` gives it to
  the agent. `qordia add agent` writes it, and the agents it writes read it, so another model of the same
  provider is a change of the manifest and not of code.
- 022a552: `windows.hide` and `windows.show` take a window off the screen and the taskbar while its page runs on, and bring
  it back without taking the keyboard. `windows.focus` shows a hidden window too. An app may hide its own windows,
  and with `windows.manage` those of others. See `docs/platform.md`.
- 022a552: With `"window": { "title": "page" }` in its manifest entry, an app's windows and their tabs have the titles of
  their pages, `document.title`, so several windows of one app can be told apart. See `docs/manifest.md`.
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
- ebcd87a: String packages give what module manifests say in other locales: an id and `#title` or
  `#description`, for a module or a setting, command, dock item or notification action it adds, and
  a setting's id, `=` and a value for that value's label. The runtime answers in the user's locale:
  `list_settings` gives each setting's title and description and its module's title, and the new
  `labels` of an `enum`'s values, which the settings page shows; commands, dock items, the current
  module, notification actions and module windows' titles follow too. The runtime's own text, in the
  tray, the About page, the sign-in page and system notifications, is under `qordia.desk.`, and the
  tray, the About page and the windows' titles change with the locale and the user who signs in. The
  test desk takes the new keys.
- ebcd87a: `theme` gives the desk's look: `get()`, `onChange(handler)` for each new look, and `setMode(mode)`
  for the user's mode, which rejects with `permission_denied` when machine policy locks it. Modules
  have it as `ctx.theme`, and React as `useTheme()`. The platform also exports `ThemeState`,
  `ThemeMode` and `ModeChoice`. A test desk's `setSystemLook({ dark, highContrast, reducedMotion })`
  says what its system asks for, and every page hears of the look that follows.
- 5bdc3e3: The launcher saves the desk's windows as a workspace, under a name the user types, and deletes the
  user's own. Its setting `searchWorkspaces` turns this off too. With no window open, saving a workspace
  now fails with `conflict`, where it stored one that closed every window once opened.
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
- 8ffb62a: Users sign in to a desk whose manifest has an `auth` section, and apps get access tokens with
  `auth.getToken`. `auth.getUser`, `signOut`, `onSignOut` and `onSessionChange` tell and change who is
  signed in. The `auth` section takes a `redirectUri` and a `session` policy, the `auth.signOut`
  permission lets an app sign the user out, and errors have the code `unauthenticated`.
- 454016f: Apps keep state on the desk with `state.get`, `set`, `delete` and `subscribe`. With the `state.shared`
  permission they share it. The desk opens with the windows it had, and `workspaces` saves and restores
  them by name. `app.onSaveState` and `getSavedState` keep state for each window. The manifest's `state`
  section changed: `state.remote` replaces `state.url`.
- 612fc82: Modules run each other's commands and see the desk's dock items.
  
  - `@qordia/module`: `ctx.commands.handle(id, handler)` handles one of the module's own commands,
    `ctx.commands.execute(id)` runs any module's, and `ctx.commands.list()` lists them all.
    `ctx.dock.items()` lists the dock items, with their icons as `data:` URLs.
  - `@qordia/protocol`: the `CommandInfo`, `DockItemInfo` and `CommandRun` types, and `command.run`
    in `DeskEvent`. A module manifest's dock item icon must be an SVG, PNG, WebP or ICO image.
  - `@qordia/testing`: modules on the test desk use commands and dock items too; dock items there
    have no icons.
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
- 612fc82: Apps and modules show the user notifications with `notifications.create`, whose buttons raise FDC3
  intents with the notification's metadata. The module granted `notifications.manage` first shows
  them, with `ctx.notifications.onCreated`; without one, the operating system does. A test desk lists
  the operating system's in `desk.systemNotifications`.
- 612fc82: `createDesk(manifest, { modules })` runs modules on the test desk, each from its
  `qordia-module.json` and its definition, and resolves once each has activated.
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
- be56eee: The runtime comes with the licences of the packages of others that it holds, each with where its source
  is, in `licenses/THIRD_PARTY_NOTICES.txt` beside its program, or in its app's resources on macOS, with
  Qordia's own licences. The About window links to them, in words that the string `aboutNotices` gives. The
  npm packages that hold WebAssembly have their own `THIRD_PARTY_NOTICES.txt`, and every npm package has
  Qordia's licences.
- c1b6d6c: Numbers in contexts arrive exactly as they were sent. Before, about one price in ten changed in its
  last digit on the way through the desktop agent.
- Updated dependencies [16539ab]
- Updated dependencies [7c4f5b8]
- Updated dependencies [f5f364e]
- Updated dependencies [63f70b0]
- Updated dependencies [3fca3e1]
- Updated dependencies [022a552]
- Updated dependencies [b260c5b]
- Updated dependencies [b221b12]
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
- Updated dependencies [540c9da]
- Updated dependencies [ccf8993]
- Updated dependencies [70eed3f]
- Updated dependencies [612fc82]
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
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [f622510]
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
  - @qordia/module@0.1.0
  - @qordia/protocol@0.1.0
  - @qordia/platform@0.1.0
  - @qordia/mcp-server@0.1.0
  - @qordia/node@0.1.0
  - @qordia/sdk-fdc3@0.1.0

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
- 5bdc3e3: The launcher saves the desk's windows as a workspace, under a name the user types, and deletes the
  user's own. Its setting `searchWorkspaces` turns this off too. With no window open, saving a workspace
  now fails with `conflict`, where it stored one that closed every window once opened.

### Patch Changes

- Updated dependencies [83d9856]
- Updated dependencies [83d9856]
- Updated dependencies [3f8581a]
- Updated dependencies [540c9da]
- Updated dependencies [540c9da]
- Updated dependencies [ccf8993]
- Updated dependencies [beb596d]
  - @qordia/protocol@0.1.0-rc.2
  - @qordia/platform@0.1.0-rc.2
  - @qordia/node@0.1.0-rc.2
  - @qordia/sdk-fdc3@0.1.0-rc.2
  - @qordia/mcp-server@0.1.0-rc.3
  - @qordia/module@0.1.0-rc.2

## 0.1.0-rc.1

### Patch Changes

- Updated dependencies [e413f06]
  - @qordia/protocol@0.1.0-rc.1
  - @qordia/module@0.1.0-rc.1
  - @qordia/platform@0.1.0-rc.1
  - @qordia/sdk-fdc3@0.1.0-rc.1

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
- ebcd87a: String packages give what module manifests say in other locales: an id and `#title` or
  `#description`, for a module or a setting, command, dock item or notification action it adds, and
  a setting's id, `=` and a value for that value's label. The runtime answers in the user's locale:
  `list_settings` gives each setting's title and description and its module's title, and the new
  `labels` of an `enum`'s values, which the settings page shows; commands, dock items, the current
  module, notification actions and module windows' titles follow too. The runtime's own text, in the
  tray, the About page, the sign-in page and system notifications, is under `qordia.desk.`, and the
  tray, the About page and the windows' titles change with the locale and the user who signs in. The
  test desk takes the new keys.
- ebcd87a: `theme` gives the desk's look: `get()`, `onChange(handler)` for each new look, and `setMode(mode)`
  for the user's mode, which rejects with `permission_denied` when machine policy locks it. Modules
  have it as `ctx.theme`, and React as `useTheme()`. The platform also exports `ThemeState`,
  `ThemeMode` and `ModeChoice`. A test desk's `setSystemLook({ dark, highContrast, reducedMotion })`
  says what its system asks for, and every page hears of the look that follows.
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
- 8ffb62a: Users sign in to a desk whose manifest has an `auth` section, and apps get access tokens with
  `auth.getToken`. `auth.getUser`, `signOut`, `onSignOut` and `onSessionChange` tell and change who is
  signed in. The `auth` section takes a `redirectUri` and a `session` policy, the `auth.signOut`
  permission lets an app sign the user out, and errors have the code `unauthenticated`.
- 454016f: Apps keep state on the desk with `state.get`, `set`, `delete` and `subscribe`. With the `state.shared`
  permission they share it. The desk opens with the windows it had, and `workspaces` saves and restores
  them by name. `app.onSaveState` and `getSavedState` keep state for each window. The manifest's `state`
  section changed: `state.remote` replaces `state.url`.
- 612fc82: Modules run each other's commands and see the desk's dock items.
  
  - `@qordia/module`: `ctx.commands.handle(id, handler)` handles one of the module's own commands,
    `ctx.commands.execute(id)` runs any module's, and `ctx.commands.list()` lists them all.
    `ctx.dock.items()` lists the dock items, with their icons as `data:` URLs.
  - `@qordia/protocol`: the `CommandInfo`, `DockItemInfo` and `CommandRun` types, and `command.run`
    in `DeskEvent`. A module manifest's dock item icon must be an SVG, PNG, WebP or ICO image.
  - `@qordia/testing`: modules on the test desk use commands and dock items too; dock items there
    have no icons.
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
- 612fc82: Apps and modules show the user notifications with `notifications.create`, whose buttons raise FDC3
  intents with the notification's metadata. The module granted `notifications.manage` first shows
  them, with `ctx.notifications.onCreated`; without one, the operating system does. A test desk lists
  the operating system's in `desk.systemNotifications`.
- 612fc82: `createDesk(manifest, { modules })` runs modules on the test desk, each from its
  `qordia-module.json` and its definition, and resolves once each has activated.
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

- c1b6d6c: Numbers in contexts arrive exactly as they were sent. Before, about one price in ten changed in its
  last digit on the way through the desktop agent.
- Updated dependencies [612fc82]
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
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [f622510]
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
  - @qordia/module@0.1.0-rc.0
  - @qordia/sdk-fdc3@0.1.0-rc.0
  - @qordia/platform@0.1.0-rc.0
  - @qordia/protocol@0.1.0-rc.0
