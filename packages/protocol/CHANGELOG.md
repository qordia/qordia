# @qordia/protocol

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
- b260c5b: A window that was maximised comes back maximised with its workspace or session, and goes back from there
  to the place it had before. It came back at its maximised size before, but not maximised.
  
  Workspaces are saved as version 2 of their schema, `workspace.v2.json`. Those of version 1 still open. An
  older runtime does not open those of version 2.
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
- 6265f9f: A floating dock keeps its size as its menu opens. On Windows the menu is a panel of its own over or under
  the bar, and what is behind the dock shows between them. The dock's buttons no longer flicker as its menu
  opens or closes above or to the left of them. Under a theme with a `mica` or `acrylic` backdrop the dock is
  solid, in the theme's colours. This version of the dock needs a runtime of this version.
  
  A module's `window.setBounds` takes `parts`, the rectangles of its window that show, and answers whether
  only those do. Given them, it moves and resizes the window at once, holds still what stays in place, and
  resolves once the page has drawn at its new size. `window.backdrop` `false` in `qordia-module.json` keeps a
  module's window solid under a theme with a backdrop.
- 2676b7c: On Windows, app windows share one window as its tabs. The user drops a window on the title bar of another,
  drags tabs along, out and into other windows, and does all of it from the keyboard and from menus too. A page
  is not loaded again as it moves, and one behind another tab still hears what others send it. A desk's layouts
  keep its tabs.
  
  Windows can have tabs by default. A desk sets `windows.tabs`, `tabIcons`, `tabCloseButtons` and `tabChannels`
  in its manifest, a user the settings `qordia.desk.tabs` and its like, and machine policy can lock them.
  
  Apps do it from their code with `windows.tab`, `windows.untab` and `windows.open(appId, { tabWith })`.
  `WindowInfo.tabs` lists the windows that share one, and `WindowInfo.shown` says whether a window is in front.
  Agents may not use the calls. See `docs/windows.md`.
- f972fe4: On Windows each app window shows its user channel as a dot with the channel's number before its title,
  and the window's own menu, which opens with Alt+Space or from the dot, changes it. The taskbar keeps the
  desk's icon. The channel's name in the title and its colour on the border are off by default. A desk sets
  each with `theme.channels` in its manifest, and a user with the settings `qordia.desk.channelIcon`,
  `channelName` and `channelBorder`. An app that uses no channels leaves them out with `window.showChannel`
  in its manifest entry. See `docs/fdc3.md`.
- b260c5b: Apps minimise, maximise and restore windows: `windows.minimize`, `windows.maximize` and
  `windows.restore`, for their own windows, or for every app's with `windows.manage`. `WindowInfo.state` says
  how a window is, and the event `window.stateChanged` tells when that changes. Agents may not use them.
- 83d9856: Machine policy has two more settings: `AgentsEnabled` keeps every agent off the desks of a
  computer, and `AllowedAgents` lists the apps that may be one.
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
- ea2e01d: The manifest has `state.local.mode`. With `memory`, a desk writes none of the user's layouts and
  state to disk, and gets them again from the state service when it starts. `cache`, the default,
  keeps them in a file as before. `@qordia/protocol` has its type, `LocalMode`.
- ea2e01d: The Storage Protocol (`schemas/state-api.yaml`) is frozen as version 1. Desks, keys and `after` are in
  base64url in its URLs, and it has a `theme` kind. `@qordia/protocol` now also has the protocol's types:
  `DocumentScope`, `DocumentKind`, `DocumentPage`, `DocumentEntry`, `DocumentChanged` and
  `Capabilities`, and every other definition of the schemas that no root names. `@qordia/protocol/storage`
  has the protocol's limits (`Limit`, from `qordia_core`) and checks generated from its schemas, such as
  `isStateDocument`, for storage services and their tests.
- ea2e01d: `@qordia/protocol/storage` has `toSegment` and `fromSegment`, the base64url of desks and keys in the
  protocol's URLs, which reads only the one spelling of each text, as Rust does. It also lists the
  scopes and kinds, in `documentScopes` and `documentKinds`.
- 55840fa: A module entry in the platform manifest can pin the module to one `.tgz` with `integrity`, its
  sha512 hash as npm writes `dist.integrity`. `source` is then the path or URL of the `.tgz`. The
  module runs only if the file matches.
  
  The runtime now serves a bundle's file only if every part of its path is a name any system can
  use: not a Windows device such as `con.js`, nothing ending in a dot or a space, and no wildcard,
  quote, angle bracket, pipe or control character. A request for any other gets 404, on every
  system.
- 55840fa: `@qordia/protocol` has the type of Qordia's machine policy, `Policy`, from `schemas/policy.v1.json`:
  the settings IT sets through Group Policy, an MDM profile or `/etc/qordia/policy.json`.
  
  The runtime now applies machine policy as it starts (see `docs/policy.md`). What changes for every
  desk, managed or not:
  - A desk on this computer resolves on its real path: the relative paths of a linked manifest
    resolve beside the file the link leads to.
  - A relative path in a manifest with an encoded slash (`%2F`, `%5C`) or a backslash is not inside
    the desk's folder, so it is refused, for desks on the network too. The folder's own URL may have
    one, as GitLab's do.
  - `--dev` gives the inspector and reloads modules only where policy leaves `DevToolsEnabled` on.
  - The tray's tooltip ends with "(unmanaged)" on a computer that no policy manages.
- 8866f99: `Policy` has three more settings (see `docs/policy.md` and `docs/network.md`):
  - `CustomCAs`: CAs that the runtime's own requests trust beside the computer's.
  - `ClientCertificateIssuers`: the CAs whose client certificates, from the user's store, the
    runtime may present when a server asks. Windows only for now.
  - `OfflineGraceMinutes`: how long a desk keeps working when it cannot reach its identity
    provider, counted from when the provider last confirmed the session. Then the session is
    `expired`, and a desk that starts after that signs in again.
  
  The first two grant trust, so only machine policy sets them: a user's value is ignored.
  
  The runtime's own requests now use rustls, with the operating system checking certificates, in
  place of Windows' own TLS. A CA in the computer's trusted roots works as before. Windows' TLS
  settings, such as its FIPS policy, no longer apply to them.
  
  On Windows, the runtime's own requests follow the user's proxy settings, a PAC file, WPAD or the
  fixed proxy, and sign in to a proxy as the Windows user, with Kerberos or NTLM. `HTTPS_PROXY` and
  `NO_PROXY` apply first, on every system (see `docs/network.md`).
  
  A pinned module's `.tgz` on a registry that wants sign-in is fetched with the registry's token,
  kept in the user's keyring as `registry:` and the registry's origin, never in the manifest (see
  `docs/manifest.md`).
  
  The manifest has `auth.roles`: the roles a desk grants its user, from a claim of the provider's ID
  token such as `groups`, worked out at sign-in (see `docs/manifest.md`). `@qordia/protocol` has its
  type, `Roles`.
- 1538de0: `@qordia/protocol` has the audit record, `AuditRecord`, from `schemas/audit-event.v1.json`: what
  the runtime and storage services did that IT may have to account for, with no token, context or
  document in it (see `docs/telemetry.md`). A failure has a `code`, from the same set as
  `PlatformError`'s.
  
  `Policy` has four more settings (see `docs/policy.md`):
  - `TelemetryMode`: `off`, `heartbeat`, `metrics` or `full`. The lowest any level sets wins, and
    left out, it is `off`.
  - `TelemetryEndpoint`: the OpenTelemetry collector telemetry goes to.
  - `AuditSinks`: where audit records go beside the runtime's audit file: syslog over TLS or TCP,
    OpenTelemetry logs, a Splunk HTTP Event Collector, or JSON lines posted to a URL.
  - `CrashReportUrl`: where crash reports are uploaded.
  
  The last three send data off the computer, so only machine policy sets them: a user's value is
  ignored.
  
  The runtime's log hides the user, the query's values and the fragment of every URL in it, as audit
  records do. WebView2 no longer sends the crash dumps of a desk's webviews to Microsoft: they stay
  on the computer. The runtime keeps a minidump when it crashes too, and sends the dumps only where
  `CrashReportUrl` says.
  
  The runtime writes its log to files in its logs folder too, as release builds on Windows have no
  console. **Collect diagnostics** in the tray, or `qordia-shell --diagnostics <file>`, writes one
  zip of the versions, policy, the manifest, the newest logs and audit files, and the list of crash
  dumps, without the secrets in them (see `docs/telemetry.md`).
- ebcd87a: `ThemeState.backdrop` says what module windows show behind their pages and title bars now: the
  theme's `chrome.backdrop`, `mica` or `acrylic`, or `none` while Windows shows none (before Windows
  11 22H2, with its transparency effects off, or in high contrast). A module page paints its own
  background while it is `none`, and leaves it clear for the backdrop otherwise.
- ebcd87a: The permission `settings.manage` lets a page list every setting of the desk and the key of each
  command, with where each comes from and whether machine policy locks it (`list_settings`,
  `list_shortcuts`), and give the user's own values and keys or take them back (`set_any_setting`,
  `set_shortcut`). A key another command has is refused with `conflict`, naming it in
  `details.command`. Pages with the permission hear `desk.settingChanged` when a setting's value for
  the user changes. New types: `SettingInfo`, `ShortcutInfo`, `DeskSettingChanged`.
- ebcd87a: A desk's manifest may name its theme (`theme`: `source`, `integrity`, `mode` and `overrides`).
  Pages may call `get_theme`, which answers with the desk's look (`ThemeState`: the mode it shows,
  the mode chosen, whether the system asks for less motion, every token and the theme's name), and
  `set_theme_mode`, which picks the user's mode. Every page hears `theme.changed` (`ThemeChanged`)
  when the look changes, which `DeskEvent` now includes. `ThemeState.locked` says whether machine
  policy locks the mode; then `set_theme_mode`, like `set_setting` for any setting it locks, rejects
  with `permission_denied` and `details.lockedBy` `policy`.
- ebcd87a: String packages give what module manifests say in other locales: an id and `#title` or
  `#description`, for a module or a setting, command, dock item or notification action it adds, and
  a setting's id, `=` and a value for that value's label. The runtime answers in the user's locale:
  `list_settings` gives each setting's title and description and its module's title, and the new
  `labels` of an `enum`'s values, which the settings page shows; commands, dock items, the current
  module, notification actions and module windows' titles follow too. The runtime's own text, in the
  tray, the About page, the sign-in page and system notifications, is under `qordia.desk.`, and the
  tray, the About page and the windows' titles change with the locale and the user who signs in. The
  test desk takes the new keys.
- ebcd87a: `ThemeState.theme.notificationSound` is the address of the theme's sound for a new notification,
  when it has one, for a page to play. The notification center plays it for each toast it shows in
  its corner, unless its new `sound` setting is `false`; the system's notifications stay silent.
- ebcd87a: An app's pages get the desk's theme: every token as a CSS custom property, such as
  `--q-color-surface`, in the cascade layer `qordia.theme`, kept current as the mode changes. An app
  whose manifest entry sets `theme.inject` to `off` (`AppTheme`) gets none. `ThemeState.variables`
  holds the same tokens by custom property. Every window's title bar follows the mode the desk shows.
- ebcd87a: A module's setting may declare `"scope": "machine"`, so a user's value of it stays on the computer
  they set it on rather than following them to their others. The dock's `position` and `reserve`
  are such settings now, as each computer's screens may differ; a value a user gave them before
  stays behind with their other settings, so the dock takes the desk's until they set it again.
- ebcd87a: `@qordia/settings`, Qordia's settings page: every setting of the desk, each with a control drawn
  from its declaration, and the key of each command, with where each comes from, for the user to give
  their own or take it back. What machine policy locks shows as locked. The runtime ships it, and a
  desk without a `modules` list gets it, with its command `qordia.settings.show` in the tray menu.
  
  `@qordia/ui-kit` gains `redraw` and `focusKey`, which keep the keyboard on the same element as a
  page redraws, as the dock and the settings page do. `CommandInfo` gains `moduleTitle`, the name of
  the module that runs the command.
- ebcd87a: Modules may show some screens of the desk in place of the runtime's own: `contributes.slots`
  names `sign-in`, `splash` or `empty-workspace`, and the first module in the desk's order that
  fills one shows it. The new permission `auth.signIn`, for modules only, lets the module in the
  `sign-in` slot sign the user in with `ctx.auth.signIn()` and `ctx.auth.cancelSignIn()`.
  `ModuleInfo.slot` names the slot a page shows, when the desk opened it for `sign-in` or `splash`.
- ebcd87a: A desk's manifest may list string packages (`strings`: each a `source` and `integrity`), and a
  theme may name a folder of strings (`strings` in `qordia-theme.json`). New types for a string
  package's manifest (`StringsManifest`), a catalog of one locale (`Catalog`, `Message`, `Plural`)
  and what a module's page gets with `get_strings` (`StringsInfo`: the chain of locales, and its
  module's strings in each of them). The desk's own setting `qordia.desk.locale` picks the locale.
  Audit records have the new types `strings.loaded` and `strings.rejected`, about a string package
  (`strings`).
  
  `validateTheme` also checks the catalogs of a theme's strings folder, as a desk refuses a theme
  whose strings are not valid.
- ebcd87a: A desk's manifest may name its team's defaults, `team: { source, integrity }`: a file
  (`schemas/team.v1.json`) of values for settings, keys for commands and tokens over the theme, each
  over the desk's own; a user's value of a setting still goes over the team's. Machine policy lets the file come only from a place
  `AllowedManifestUrls` allows, unless the manifest pins it. The audit records `team.loaded` and
  `team.rejected` say whether it loaded, and `ThemeState.choice` is the team's mode when the user
  has picked none.
- ebcd87a: `ThemeInfo` gives the address of the theme's `logo`, when it has one, for a page to show: its logo
  for dark backgrounds in dark mode, and in high contrast when the system is dark, else its logo.
- ebcd87a: Exports the types of a theme package's manifest, `qordia-theme.json` (`ThemeManifest`, from
  `schemas/theme.v1.json`), and of the tokens every theme gives (`ThemeTokens`, from
  `schemas/theme-tokens.v1.json`).
- 534e734: `FleetReport` is what the admin service (`docs/admin-service.md`) tells an admin of the installations of
  a desk. Heartbeats name theirs with a random id, `qordia.installation`.
- 534e734: Each app of a desk now has its own cookies and storage, which no other app can read. Apps in the desk
  manifest may share theirs by naming the same `session`, and may have to, as they no longer share a
  sign-in. What an app stored before is not carried over. With `state.local.mode` `memory`, what pages
  store stays off the disk too.
- 534e734: `protection.clipboard` of an app in the desk manifest says where its user may paste what they copy in
  its windows: anywhere, in the desk, in the app, or nowhere. Machine policy can limit every app and
  module with `DataProtectionClipboard`. The protocol has `KeptCopy`, a copy that stays in the desk.
- 534e734: An app's `protection` in the desk manifest blocks screenshots and recordings of its windows, printing,
  and downloads. Machine policy can block them for every app and module with `DataProtectionCapture`,
  `DataProtectionPrint` and `DataProtectionDownload`. A window that the system cannot keep out of
  screenshots is recorded as `window.unprotected` in the audit log.
- 534e734: `workspaces.publish(name, { role })` gives the team a copy of one of the user's own workspaces, for everyone
  or for one role, and `unpublish` takes it back. Both need the new permission `workspaces.publish`, and
  the user one of the roles in the manifest's `auth.roles.admins`. The audit event
  `workspace.published` is now recorded, with the role.
- 534e734: An app or a module in the desk manifest can list the `roles` it is for, from `auth.roles.grants`. For
  users without one of them the desk is as if it did not list the app or module. The desk works the
  roles out again whenever the provider sends a new ID token.
- 534e734: `state.remote.kinds` in the desk manifest sends a kind of document, such as saved layouts, to a state
  service of its own. `AllowedStateServices` covers each of them.
- 534e734: `team.roles` in the manifest names a file of the team's defaults for a role, over the one for
  everyone: values for settings, keys for commands and tokens over the theme.
- 534e734: A team's documents can be for one role each. The Storage Protocol v1 gains the query `role` for the
  scope `team` and the capability `teamRoles`, and the manifest `auth.roles.admins`, whose users may
  write them. `qordia-storage-server` reads the roles from the manifests in `QORDIA_DESKS`
  (`createStorageServer` takes them as `desks`). The conformance suite checks them with `--team-desk`,
  `--team-role` and two more tokens.
  
  `namespace` of `@qordia/storage-provider-kit` takes an `Owner`, and `checkProvider` checks that
  documents of two namespaces have two ETags.
- e413f06: Machine policy has two new settings: `UpdateRing` (`pilot` or `broad`), whether a computer takes
  each version of Qordia as soon as it is released or once it has been out for a week, and
  `UpdateMirrorUrl`, a folder of the computer's own that the launcher and the runtime fetch versions
  and channels from in place of qordia.app and GitHub. The heartbeat names the channel and the ring
  each installation updates in, and the admin service's fleet counts installations by them.
  `@qordia/protocol`'s `Policy` and `FleetGroup` types have them, and `qordia validate` checks the
  settings. See `docs/deploy.md`.
- e4c2b08: A desk with a state service syncs once more before it quits or signs the user out, for at most 3 seconds,
  and when the user logs off from Windows, for at most 2. So what they changed last is there on their next
  computer, and a desk with `state.local.mode` `memory` no longer loses it. The desk's windows are also
  saved at log-off.
- e4c2b08: A signed desk opens while its server is down. The runtime keeps the last manifest of each desk whose
  signature machine policy checks, and opens the desk from it, checked again, when the server cannot be
  reached or answers with an error of its own. The user is told, and the audit event `manifest.loaded`
  says when the server last gave the manifest. `OfflineGraceMinutes` now also limits how old that may be,
  and `0` turns it off. A team file that the manifest pins opens from a copy too. See `docs/resilience.md`.
- e4c2b08: A page that crashes loads again in its window, on its user channel and with the state it saved, up to
  three times in ten minutes. So does every page once WebView2's browser process ends. On Windows the
  desk asks the user about an app that hangs. The audit event `page.failed` records each failure. See
  `docs/resilience.md`.
- e4c2b08: On Windows, the runtime starts again by itself after it crashes or stops responding for a minute, at
  most three times in 10 minutes, with its windows as it last saved them. The user is told, and the audit
  event `runtime.restarted` records it. A desk started with `--dev` does not. See `docs/resilience.md`.
- 2ee7bdb: Ship the generated `PlatformManifest` types from `schemas/platform-manifest.v1.json`: the
  desk's branding, apps (FDC3 App Directory v2 records plus `window`, `permissions` and `auth`),
  workspaces, modules, sign-in and state service.
  
  `PlatformError.message` is now a plain string. The schema documents its limit (1024 characters),
  and the runtime cuts longer messages before they cross a boundary.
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
- 1b11dcb: Ship the generated window types (`WindowInfo`, `WindowEvent`, `Position` and `Size`), and the
  `windows.manage` permission, which lets an app see, control and hear from every app's windows.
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
- 612fc82: Modules run each other's commands and see the desk's dock items.
  
  - `@qordia/module`: `ctx.commands.handle(id, handler)` handles one of the module's own commands,
    `ctx.commands.execute(id)` runs any module's, and `ctx.commands.list()` lists them all.
    `ctx.dock.items()` lists the dock items, with their icons as `data:` URLs.
  - `@qordia/protocol`: the `CommandInfo`, `DockItemInfo` and `CommandRun` types, and `command.run`
    in `DeskEvent`. A module manifest's dock item icon must be an SVG, PNG, WebP or ICO image.
  - `@qordia/testing`: modules on the test desk use commands and dock items too; dock items there
    have no icons.
- 612fc82: Modules' command hotkeys work: one runs its command while someone is signed in and a window of the
  desk has the keyboard. The desk takes the key from the system only then, so other programs keep it.
  The launcher's `qordia.launcher.show` is on Ctrl+Space, and a desk gives it another key with
  `modules[].hotkeys`.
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
- 612fc82: `@qordia/protocol` has the types of the module manifest (`qordia-module.json`), `ModuleManifest`
  and its parts. The platform manifest's `modules` entries take `permissions` (the most the module
  may have), `settings` and `hotkeys`, and there are five new permissions: `channels.manage`, and
  `intents.resolve`, `notifications.manage`, `broadcasts.intercept` and `desk.inspect`, which only
  modules may have.
- 612fc82: On a desk started with `--dev`, a module whose files are on this computer reloads when its `main`
  changes, once the file has stayed the same for half a second: its window hides and loads its page
  again. A changed `qordia-module.json` applies only once the desk starts again, which the log and the
  inspector's activity note.
- 612fc82: A module places its own window: `ctx.window.monitors()` lists the monitors, at the scale of the
  module's window, and `ctx.window.setBounds({ position, size })` moves and resizes it.
  `@qordia/protocol` has the `Monitor` and `Rect` types, and `wholePosition` and `wholeSize`, which
  round a page's pixels as the runtime takes them. The intent resolver opens in the middle of the
  primary monitor.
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
- 612fc82: The runtime's own page only signs the user in or out, and the launcher module lists and opens the
  apps. The runtime refuses that page every other call.
  
  - The first command in the tray menu is the desk's home: a click on the tray icon, or starting the
    desk again, runs it, or brings the sign-in page to the front while nobody is signed in. The
    right button opens the menu. A home or tray command that does not run says why in a system
    notification.
  - Without `platform.startWorkspace`, no app opens, and nothing shows in place of one.
- f622510: The messages of a desk's local bridge, for programs outside the desk: `WscpMessage`, the handshake
  that the draft FDC3 WebSocket Connection Protocol 1.0 defines, `QordiaMessage`, Qordia's own calls
  and events beside FDC3's, and `BridgeFile`, where a running desk's bridge listens.
  
  A `Choice` that the intent resolver is asked about may have a `program` (`ChoiceProgram`): a running
  program of an app of `type` `other`, with its place among its app's programs. The intent resolver
  shows it as a running program, not as a new window.
- f622510: The audit records `extension.failed`, each time an extension's program fails, with how, and
  `extension.stopped`, once it failed too often and the desk leaves it stopped. A `bridge.connected`
  record names the app's instance that joined, or the extension.
- f622510: `qordia extension pack` writes the npm packages of an extension whose program is a binary: one for
  each platform, which npm installs only on that platform, and the extension's own, which lists them
  as optional dependencies and names each binary in its `process.bin`. Its users install it with npm
  alone and never compile. See docs/bridge.md.
  
  The module manifest's schema names the six platforms a binary may be for, as the type
  `ProgramPlatform`, so an editor flags any other name in `process.bin`.
- f622510: A module may be an extension: its `qordia-module.json` gives `process` in place of `main`, a
  binary for each platform (`bin`, by Node.js platform name) or a script for Node.js (`node`), which
  the runtime starts and which joins the desk over its local bridge. `main` is no longer required:
  a module gives exactly one of the two. The platform manifest's new `extensions` lists them, with
  the same entries as `modules`, from packages or folders beside the manifest only (see
  `docs/manifest.md#extensions`).
- f622510: An app in the platform manifest may be of `type` `other`: a program that runs outside the desk, such
  as a Node.js service, and joins it over the local bridge. Its `details` is `{}`, and it gives none
  of `window`, `session`, `protection` and `theme`. The desk never starts one: `open` and
  `windows.open` refuse it, `windows.apps()` leaves it out, and other apps find it and raise its
  intents only while it runs. `AppDetails` is now one type, whose `url` only a web app gives.
  
  `Policy` has `BridgeEnabled`: when false, desks open no local bridge and start none of their
  extensions (see `docs/policy.md`).
- 1eb223a: Make and run a desk with Node.js alone: `npx create-qordia` writes a desk with two apps linked over
  FDC3, in React, Vue, Svelte or plain JavaScript, and `qordia dev` opens it with each app on a Vite
  dev server. `qordia run` opens a desk as its users see it, and `qordia add extension <name>
  --node | --rust | --dotnet` adds a program the desk starts, from a template.
  
  The CLI runs the signed Qordia runtime: from its cache, from the npm package of this computer's
  platform, or downloaded from the release or the mirror `QORDIA_RUNTIME_MIRROR` names, through the
  computer's proxy. It checks the release's signature, its version and every file's hash before it
  keeps or runs it. A desk names its runtime in the manifest's new `runtime.version`. See
  docs/cli.md.
  
  `qordia add app` and `qordia add module` add a web app or a web module from the templates.
  `qordia validate` checks a manifest, and the manifests of the modules in the desk's folders, as the
  runtime does, and with `--policy` a file of machine policy; each problem names its file, line,
  fix and docs. `qordia package` writes a desk for a web server, with the link and shortcuts that
  open it, and `--installer` an installer of the desk with its runtime, in the desk's name and icon.
  `qordia doctor` checks what desks need on a computer, and says which proxy and certificate
  authorities downloads use. `qordia diagnostics` writes a desk's diagnostics with its runtime.
  `qordia storage serve` runs the storage service a desk installs, and `qordia storage test` runs the
  Storage Protocol tests against any service.
  
  `qordia add theme` now changes only the manifest's `theme`, and keeps the rest as it is written.
- 7dabeb5: Adds `RuntimeChannel`, the file at `https://qordia.app/releases/<channel>.json` that names the
  newest release of the runtime on a channel, which a runtime the launcher started reads to learn of
  an update. A runtime release's statement and a channel's file may now hold fields and platforms a
  reader does not know, which it ignores, so that a later release may add some without breaking the
  CLIs and runtimes already installed.
  
  The CLI's library exports `RUNTIME_FOLDER`, the folder of a runtime's files beside its statement,
  which the launcher reads by the same name.
- 7dabeb5: Machine policy has two new settings, `UpdateMode` (`off`, `managed` or `self`) and
  `UpdateChannel` (`stable` or `beta`): which versions of Qordia are fetched for the user, beside
  those installed, and where updates come from. `@qordia/protocol`'s `Policy` type has them, and
  `qordia validate` checks them. See `docs/policy.md`.
- 7dabeb5: A runtime release's statement may list the earlier versions it withdraws (`withdrawn` in
  `RuntimeRelease`), as a hole is known in them. The CLI refuses a statement that withdraws a version
  that is not earlier than its own.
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

- 63f70b0: The desk describes its tools `open_app` and `raise_intent` to agents more plainly: which of the two opens
  an app, and that nothing is done yet when `raise_intent` answers with a list of apps. A small model such
  as `qwen3:8b` often took that list for success.
- ebcd87a: A user's own keys for commands go before the team's, the desk's and the commands' own, and follow
  them to their other computers with their settings. Machine policy's `LockedSettings` may name a
  command, such as `qordia.launcher.show`, so users keep the key the team, the desk or its module
  gives it.
- ce2b89d: Scaffold the package and ship the generated `PlatformError` and `ErrorCode` types from
  `schemas/error.v1.json`.
- 612fc82: A module's window without a frame may be as small as 32 by 32, so a bar or a one-line toast fits:
  `ctx.window.setBounds()` and the module manifest's `window` take sizes from there. An app's
  window is still at least 200 by 150.

## 0.1.0-rc.2

### Minor Changes

- 83d9856: Machine policy has two more settings: `AgentsEnabled` keeps every agent off the desks of a
  computer, and `AllowedAgents` lists the apps that may be one.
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

## 0.1.0-rc.1

### Minor Changes

- e413f06: Machine policy has two new settings: `UpdateRing` (`pilot` or `broad`), whether a computer takes
  each version of Qordia as soon as it is released or once it has been out for a week, and
  `UpdateMirrorUrl`, a folder of the computer's own that the launcher and the runtime fetch versions
  and channels from in place of qordia.app and GitHub. The heartbeat names the channel and the ring
  each installation updates in, and the admin service's fleet counts installations by them.
  `@qordia/protocol`'s `Policy` and `FleetGroup` types have them, and `qordia validate` checks the
  settings. See `docs/deploy.md`.

## 0.1.0-rc.0

### Minor Changes

- c1b6d6c: `window.fdc3` is FDC3 3.0. "Coming from FDC3 2.x" in docs/fdc3.md lists what that removes, changes and
  adds.
  
  In `@qordia/react`, `useFdc3Context` now returns `{ context, metadata }`, and `useClearContext` is new.
  
  An app in the desk manifest may have an `fdc3Version`.
  
  Every package needs Node.js 22 or later.
- ea2e01d: The manifest has `state.local.mode`. With `memory`, a desk writes none of the user's layouts and
  state to disk, and gets them again from the state service when it starts. `cache`, the default,
  keeps them in a file as before. `@qordia/protocol` has its type, `LocalMode`.
- ea2e01d: The Storage Protocol (`schemas/state-api.yaml`) is frozen as version 1. Desks, keys and `after` are in
  base64url in its URLs, and it has a `theme` kind. `@qordia/protocol` now also has the protocol's types:
  `DocumentScope`, `DocumentKind`, `DocumentPage`, `DocumentEntry`, `DocumentChanged` and
  `Capabilities`, and every other definition of the schemas that no root names. `@qordia/protocol/storage`
  has the protocol's limits (`Limit`, from `qordia_core`) and checks generated from its schemas, such as
  `isStateDocument`, for storage services and their tests.
- ea2e01d: `@qordia/protocol/storage` has `toSegment` and `fromSegment`, the base64url of desks and keys in the
  protocol's URLs, which reads only the one spelling of each text, as Rust does. It also lists the
  scopes and kinds, in `documentScopes` and `documentKinds`.
- 55840fa: A module entry in the platform manifest can pin the module to one `.tgz` with `integrity`, its
  sha512 hash as npm writes `dist.integrity`. `source` is then the path or URL of the `.tgz`. The
  module runs only if the file matches.
  
  The runtime now serves a bundle's file only if every part of its path is a name any system can
  use: not a Windows device such as `con.js`, nothing ending in a dot or a space, and no wildcard,
  quote, angle bracket, pipe or control character. A request for any other gets 404, on every
  system.
- 55840fa: `@qordia/protocol` has the type of Qordia's machine policy, `Policy`, from `schemas/policy.v1.json`:
  the settings IT sets through Group Policy, an MDM profile or `/etc/qordia/policy.json`.
  
  The runtime now applies machine policy as it starts (see `docs/policy.md`). What changes for every
  desk, managed or not:
  - A desk on this computer resolves on its real path: the relative paths of a linked manifest
    resolve beside the file the link leads to.
  - A relative path in a manifest with an encoded slash (`%2F`, `%5C`) or a backslash is not inside
    the desk's folder, so it is refused, for desks on the network too. The folder's own URL may have
    one, as GitLab's do.
  - `--dev` gives the inspector and reloads modules only where policy leaves `DevToolsEnabled` on.
  - The tray's tooltip ends with "(unmanaged)" on a computer that no policy manages.
- 8866f99: `Policy` has three more settings (see `docs/policy.md` and `docs/network.md`):
  - `CustomCAs`: CAs that the runtime's own requests trust beside the computer's.
  - `ClientCertificateIssuers`: the CAs whose client certificates, from the user's store, the
    runtime may present when a server asks. Windows only for now.
  - `OfflineGraceMinutes`: how long a desk keeps working when it cannot reach its identity
    provider, counted from when the provider last confirmed the session. Then the session is
    `expired`, and a desk that starts after that signs in again.
  
  The first two grant trust, so only machine policy sets them: a user's value is ignored.
  
  The runtime's own requests now use rustls, with the operating system checking certificates, in
  place of Windows' own TLS. A CA in the computer's trusted roots works as before. Windows' TLS
  settings, such as its FIPS policy, no longer apply to them.
  
  On Windows, the runtime's own requests follow the user's proxy settings, a PAC file, WPAD or the
  fixed proxy, and sign in to a proxy as the Windows user, with Kerberos or NTLM. `HTTPS_PROXY` and
  `NO_PROXY` apply first, on every system (see `docs/network.md`).
  
  A pinned module's `.tgz` on a registry that wants sign-in is fetched with the registry's token,
  kept in the user's keyring as `registry:` and the registry's origin, never in the manifest (see
  `docs/manifest.md`).
  
  The manifest has `auth.roles`: the roles a desk grants its user, from a claim of the provider's ID
  token such as `groups`, worked out at sign-in (see `docs/manifest.md`). `@qordia/protocol` has its
  type, `Roles`.
- 1538de0: `@qordia/protocol` has the audit record, `AuditRecord`, from `schemas/audit-event.v1.json`: what
  the runtime and storage services did that IT may have to account for, with no token, context or
  document in it (see `docs/telemetry.md`). A failure has a `code`, from the same set as
  `PlatformError`'s.
  
  `Policy` has four more settings (see `docs/policy.md`):
  - `TelemetryMode`: `off`, `heartbeat`, `metrics` or `full`. The lowest any level sets wins, and
    left out, it is `off`.
  - `TelemetryEndpoint`: the OpenTelemetry collector telemetry goes to.
  - `AuditSinks`: where audit records go beside the runtime's audit file: syslog over TLS or TCP,
    OpenTelemetry logs, a Splunk HTTP Event Collector, or JSON lines posted to a URL.
  - `CrashReportUrl`: where crash reports are uploaded.
  
  The last three send data off the computer, so only machine policy sets them: a user's value is
  ignored.
  
  The runtime's log hides the user, the query's values and the fragment of every URL in it, as audit
  records do. WebView2 no longer sends the crash dumps of a desk's webviews to Microsoft: they stay
  on the computer. The runtime keeps a minidump when it crashes too, and sends the dumps only where
  `CrashReportUrl` says.
  
  The runtime writes its log to files in its logs folder too, as release builds on Windows have no
  console. **Collect diagnostics** in the tray, or `qordia-shell --diagnostics <file>`, writes one
  zip of the versions, policy, the manifest, the newest logs and audit files, and the list of crash
  dumps, without the secrets in them (see `docs/telemetry.md`).
- ebcd87a: `ThemeState.backdrop` says what module windows show behind their pages and title bars now: the
  theme's `chrome.backdrop`, `mica` or `acrylic`, or `none` while Windows shows none (before Windows
  11 22H2, with its transparency effects off, or in high contrast). A module page paints its own
  background while it is `none`, and leaves it clear for the backdrop otherwise.
- ebcd87a: The permission `settings.manage` lets a page list every setting of the desk and the key of each
  command, with where each comes from and whether machine policy locks it (`list_settings`,
  `list_shortcuts`), and give the user's own values and keys or take them back (`set_any_setting`,
  `set_shortcut`). A key another command has is refused with `conflict`, naming it in
  `details.command`. Pages with the permission hear `desk.settingChanged` when a setting's value for
  the user changes. New types: `SettingInfo`, `ShortcutInfo`, `DeskSettingChanged`.
- ebcd87a: A desk's manifest may name its theme (`theme`: `source`, `integrity`, `mode` and `overrides`).
  Pages may call `get_theme`, which answers with the desk's look (`ThemeState`: the mode it shows,
  the mode chosen, whether the system asks for less motion, every token and the theme's name), and
  `set_theme_mode`, which picks the user's mode. Every page hears `theme.changed` (`ThemeChanged`)
  when the look changes, which `DeskEvent` now includes. `ThemeState.locked` says whether machine
  policy locks the mode; then `set_theme_mode`, like `set_setting` for any setting it locks, rejects
  with `permission_denied` and `details.lockedBy` `policy`.
- ebcd87a: String packages give what module manifests say in other locales: an id and `#title` or
  `#description`, for a module or a setting, command, dock item or notification action it adds, and
  a setting's id, `=` and a value for that value's label. The runtime answers in the user's locale:
  `list_settings` gives each setting's title and description and its module's title, and the new
  `labels` of an `enum`'s values, which the settings page shows; commands, dock items, the current
  module, notification actions and module windows' titles follow too. The runtime's own text, in the
  tray, the About page, the sign-in page and system notifications, is under `qordia.desk.`, and the
  tray, the About page and the windows' titles change with the locale and the user who signs in. The
  test desk takes the new keys.
- ebcd87a: `ThemeState.theme.notificationSound` is the address of the theme's sound for a new notification,
  when it has one, for a page to play. The notification center plays it for each toast it shows in
  its corner, unless its new `sound` setting is `false`; the system's notifications stay silent.
- ebcd87a: An app's pages get the desk's theme: every token as a CSS custom property, such as
  `--q-color-surface`, in the cascade layer `qordia.theme`, kept current as the mode changes. An app
  whose manifest entry sets `theme.inject` to `off` (`AppTheme`) gets none. `ThemeState.variables`
  holds the same tokens by custom property. Every window's title bar follows the mode the desk shows.
- ebcd87a: A module's setting may declare `"scope": "machine"`, so a user's value of it stays on the computer
  they set it on rather than following them to their others. The dock's `position` and `reserve`
  are such settings now, as each computer's screens may differ; a value a user gave them before
  stays behind with their other settings, so the dock takes the desk's until they set it again.
- ebcd87a: `@qordia/settings`, Qordia's settings page: every setting of the desk, each with a control drawn
  from its declaration, and the key of each command, with where each comes from, for the user to give
  their own or take it back. What machine policy locks shows as locked. The runtime ships it, and a
  desk without a `modules` list gets it, with its command `qordia.settings.show` in the tray menu.
  
  `@qordia/ui-kit` gains `redraw` and `focusKey`, which keep the keyboard on the same element as a
  page redraws, as the dock and the settings page do. `CommandInfo` gains `moduleTitle`, the name of
  the module that runs the command.
- ebcd87a: Modules may show some screens of the desk in place of the runtime's own: `contributes.slots`
  names `sign-in`, `splash` or `empty-workspace`, and the first module in the desk's order that
  fills one shows it. The new permission `auth.signIn`, for modules only, lets the module in the
  `sign-in` slot sign the user in with `ctx.auth.signIn()` and `ctx.auth.cancelSignIn()`.
  `ModuleInfo.slot` names the slot a page shows, when the desk opened it for `sign-in` or `splash`.
- ebcd87a: A desk's manifest may list string packages (`strings`: each a `source` and `integrity`), and a
  theme may name a folder of strings (`strings` in `qordia-theme.json`). New types for a string
  package's manifest (`StringsManifest`), a catalog of one locale (`Catalog`, `Message`, `Plural`)
  and what a module's page gets with `get_strings` (`StringsInfo`: the chain of locales, and its
  module's strings in each of them). The desk's own setting `qordia.desk.locale` picks the locale.
  Audit records have the new types `strings.loaded` and `strings.rejected`, about a string package
  (`strings`).
  
  `validateTheme` also checks the catalogs of a theme's strings folder, as a desk refuses a theme
  whose strings are not valid.
- ebcd87a: A desk's manifest may name its team's defaults, `team: { source, integrity }`: a file
  (`schemas/team.v1.json`) of values for settings, keys for commands and tokens over the theme, each
  over the desk's own; a user's value of a setting still goes over the team's. Machine policy lets the file come only from a place
  `AllowedManifestUrls` allows, unless the manifest pins it. The audit records `team.loaded` and
  `team.rejected` say whether it loaded, and `ThemeState.choice` is the team's mode when the user
  has picked none.
- ebcd87a: `ThemeInfo` gives the address of the theme's `logo`, when it has one, for a page to show: its logo
  for dark backgrounds in dark mode, and in high contrast when the system is dark, else its logo.
- ebcd87a: Exports the types of a theme package's manifest, `qordia-theme.json` (`ThemeManifest`, from
  `schemas/theme.v1.json`), and of the tokens every theme gives (`ThemeTokens`, from
  `schemas/theme-tokens.v1.json`).
- 534e734: `FleetReport` is what the admin service (`docs/admin-service.md`) tells an admin of the installations of
  a desk. Heartbeats name theirs with a random id, `qordia.installation`.
- 534e734: Each app of a desk now has its own cookies and storage, which no other app can read. Apps in the desk
  manifest may share theirs by naming the same `session`, and may have to, as they no longer share a
  sign-in. What an app stored before is not carried over. With `state.local.mode` `memory`, what pages
  store stays off the disk too.
- 534e734: `protection.clipboard` of an app in the desk manifest says where its user may paste what they copy in
  its windows: anywhere, in the desk, in the app, or nowhere. Machine policy can limit every app and
  module with `DataProtectionClipboard`. The protocol has `KeptCopy`, a copy that stays in the desk.
- 534e734: An app's `protection` in the desk manifest blocks screenshots and recordings of its windows, printing,
  and downloads. Machine policy can block them for every app and module with `DataProtectionCapture`,
  `DataProtectionPrint` and `DataProtectionDownload`. A window that the system cannot keep out of
  screenshots is recorded as `window.unprotected` in the audit log.
- 534e734: `workspaces.publish(name, { role })` gives the team a copy of one of the user's own workspaces, for everyone
  or for one role, and `unpublish` takes it back. Both need the new permission `workspaces.publish`, and
  the user one of the roles in the manifest's `auth.roles.admins`. The audit event
  `workspace.published` is now recorded, with the role.
- 534e734: An app or a module in the desk manifest can list the `roles` it is for, from `auth.roles.grants`. For
  users without one of them the desk is as if it did not list the app or module. The desk works the
  roles out again whenever the provider sends a new ID token.
- 534e734: `state.remote.kinds` in the desk manifest sends a kind of document, such as saved layouts, to a state
  service of its own. `AllowedStateServices` covers each of them.
- 534e734: `team.roles` in the manifest names a file of the team's defaults for a role, over the one for
  everyone: values for settings, keys for commands and tokens over the theme.
- 534e734: A team's documents can be for one role each. The Storage Protocol v1 gains the query `role` for the
  scope `team` and the capability `teamRoles`, and the manifest `auth.roles.admins`, whose users may
  write them. `qordia-storage-server` reads the roles from the manifests in `QORDIA_DESKS`
  (`createStorageServer` takes them as `desks`). The conformance suite checks them with `--team-desk`,
  `--team-role` and two more tokens.
  
  `namespace` of `@qordia/storage-provider-kit` takes an `Owner`, and `checkProvider` checks that
  documents of two namespaces have two ETags.
- e4c2b08: A desk with a state service syncs once more before it quits or signs the user out, for at most 3 seconds,
  and when the user logs off from Windows, for at most 2. So what they changed last is there on their next
  computer, and a desk with `state.local.mode` `memory` no longer loses it. The desk's windows are also
  saved at log-off.
- e4c2b08: A signed desk opens while its server is down. The runtime keeps the last manifest of each desk whose
  signature machine policy checks, and opens the desk from it, checked again, when the server cannot be
  reached or answers with an error of its own. The user is told, and the audit event `manifest.loaded`
  says when the server last gave the manifest. `OfflineGraceMinutes` now also limits how old that may be,
  and `0` turns it off. A team file that the manifest pins opens from a copy too. See `docs/resilience.md`.
- e4c2b08: A page that crashes loads again in its window, on its user channel and with the state it saved, up to
  three times in ten minutes. So does every page once WebView2's browser process ends. On Windows the
  desk asks the user about an app that hangs. The audit event `page.failed` records each failure. See
  `docs/resilience.md`.
- e4c2b08: On Windows, the runtime starts again by itself after it crashes or stops responding for a minute, at
  most three times in 10 minutes, with its windows as it last saved them. The user is told, and the audit
  event `runtime.restarted` records it. A desk started with `--dev` does not. See `docs/resilience.md`.
- 2ee7bdb: Ship the generated `PlatformManifest` types from `schemas/platform-manifest.v1.json`: the
  desk's branding, apps (FDC3 App Directory v2 records plus `window`, `permissions` and `auth`),
  workspaces, modules, sign-in and state service.
  
  `PlatformError.message` is now a plain string. The schema documents its limit (1024 characters),
  and the runtime cuts longer messages before they cross a boundary.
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
- 1b11dcb: Ship the generated window types (`WindowInfo`, `WindowEvent`, `Position` and `Size`), and the
  `windows.manage` permission, which lets an app see, control and hear from every app's windows.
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
- 612fc82: Modules run each other's commands and see the desk's dock items.
  
  - `@qordia/module`: `ctx.commands.handle(id, handler)` handles one of the module's own commands,
    `ctx.commands.execute(id)` runs any module's, and `ctx.commands.list()` lists them all.
    `ctx.dock.items()` lists the dock items, with their icons as `data:` URLs.
  - `@qordia/protocol`: the `CommandInfo`, `DockItemInfo` and `CommandRun` types, and `command.run`
    in `DeskEvent`. A module manifest's dock item icon must be an SVG, PNG, WebP or ICO image.
  - `@qordia/testing`: modules on the test desk use commands and dock items too; dock items there
    have no icons.
- 612fc82: Modules' command hotkeys work: one runs its command while someone is signed in and a window of the
  desk has the keyboard. The desk takes the key from the system only then, so other programs keep it.
  The launcher's `qordia.launcher.show` is on Ctrl+Space, and a desk gives it another key with
  `modules[].hotkeys`.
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
- 612fc82: `@qordia/protocol` has the types of the module manifest (`qordia-module.json`), `ModuleManifest`
  and its parts. The platform manifest's `modules` entries take `permissions` (the most the module
  may have), `settings` and `hotkeys`, and there are five new permissions: `channels.manage`, and
  `intents.resolve`, `notifications.manage`, `broadcasts.intercept` and `desk.inspect`, which only
  modules may have.
- 612fc82: On a desk started with `--dev`, a module whose files are on this computer reloads when its `main`
  changes, once the file has stayed the same for half a second: its window hides and loads its page
  again. A changed `qordia-module.json` applies only once the desk starts again, which the log and the
  inspector's activity note.
- 612fc82: A module places its own window: `ctx.window.monitors()` lists the monitors, at the scale of the
  module's window, and `ctx.window.setBounds({ position, size })` moves and resizes it.
  `@qordia/protocol` has the `Monitor` and `Rect` types, and `wholePosition` and `wholeSize`, which
  round a page's pixels as the runtime takes them. The intent resolver opens in the middle of the
  primary monitor.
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
- 612fc82: The runtime's own page only signs the user in or out, and the launcher module lists and opens the
  apps. The runtime refuses that page every other call.
  
  - The first command in the tray menu is the desk's home: a click on the tray icon, or starting the
    desk again, runs it, or brings the sign-in page to the front while nobody is signed in. The
    right button opens the menu. A home or tray command that does not run says why in a system
    notification.
  - Without `platform.startWorkspace`, no app opens, and nothing shows in place of one.
- f622510: The messages of a desk's local bridge, for programs outside the desk: `WscpMessage`, the handshake
  that the draft FDC3 WebSocket Connection Protocol 1.0 defines, `QordiaMessage`, Qordia's own calls
  and events beside FDC3's, and `BridgeFile`, where a running desk's bridge listens.
  
  A `Choice` that the intent resolver is asked about may have a `program` (`ChoiceProgram`): a running
  program of an app of `type` `other`, with its place among its app's programs. The intent resolver
  shows it as a running program, not as a new window.
- f622510: The audit records `extension.failed`, each time an extension's program fails, with how, and
  `extension.stopped`, once it failed too often and the desk leaves it stopped. A `bridge.connected`
  record names the app's instance that joined, or the extension.
- f622510: `qordia extension pack` writes the npm packages of an extension whose program is a binary: one for
  each platform, which npm installs only on that platform, and the extension's own, which lists them
  as optional dependencies and names each binary in its `process.bin`. Its users install it with npm
  alone and never compile. See docs/bridge.md.
  
  The module manifest's schema names the six platforms a binary may be for, as the type
  `ProgramPlatform`, so an editor flags any other name in `process.bin`.
- f622510: A module may be an extension: its `qordia-module.json` gives `process` in place of `main`, a
  binary for each platform (`bin`, by Node.js platform name) or a script for Node.js (`node`), which
  the runtime starts and which joins the desk over its local bridge. `main` is no longer required:
  a module gives exactly one of the two. The platform manifest's new `extensions` lists them, with
  the same entries as `modules`, from packages or folders beside the manifest only (see
  `docs/manifest.md#extensions`).
- f622510: An app in the platform manifest may be of `type` `other`: a program that runs outside the desk, such
  as a Node.js service, and joins it over the local bridge. Its `details` is `{}`, and it gives none
  of `window`, `session`, `protection` and `theme`. The desk never starts one: `open` and
  `windows.open` refuse it, `windows.apps()` leaves it out, and other apps find it and raise its
  intents only while it runs. `AppDetails` is now one type, whose `url` only a web app gives.
  
  `Policy` has `BridgeEnabled`: when false, desks open no local bridge and start none of their
  extensions (see `docs/policy.md`).
- 1eb223a: Make and run a desk with Node.js alone: `npx create-qordia` writes a desk with two apps linked over
  FDC3, in React, Vue, Svelte or plain JavaScript, and `qordia dev` opens it with each app on a Vite
  dev server. `qordia run` opens a desk as its users see it, and `qordia add extension <name>
  --node | --rust | --dotnet` adds a program the desk starts, from a template.
  
  The CLI runs the signed Qordia runtime: from its cache, from the npm package of this computer's
  platform, or downloaded from the release or the mirror `QORDIA_RUNTIME_MIRROR` names, through the
  computer's proxy. It checks the release's signature, its version and every file's hash before it
  keeps or runs it. A desk names its runtime in the manifest's new `runtime.version`. See
  docs/cli.md.
  
  `qordia add app` and `qordia add module` add a web app or a web module from the templates.
  `qordia validate` checks a manifest, and the manifests of the modules in the desk's folders, as the
  runtime does, and with `--policy` a file of machine policy; each problem names its file, line,
  fix and docs. `qordia package` writes a desk for a web server, with the link and shortcuts that
  open it, and `--installer` an installer of the desk with its runtime, in the desk's name and icon.
  `qordia doctor` checks what desks need on a computer, and says which proxy and certificate
  authorities downloads use. `qordia diagnostics` writes a desk's diagnostics with its runtime.
  `qordia storage serve` runs the storage service a desk installs, and `qordia storage test` runs the
  Storage Protocol tests against any service.
  
  `qordia add theme` now changes only the manifest's `theme`, and keeps the rest as it is written.
- 7dabeb5: Adds `RuntimeChannel`, the file at `https://qordia.app/releases/<channel>.json` that names the
  newest release of the runtime on a channel, which a runtime the launcher started reads to learn of
  an update. A runtime release's statement and a channel's file may now hold fields and platforms a
  reader does not know, which it ignores, so that a later release may add some without breaking the
  CLIs and runtimes already installed.
  
  The CLI's library exports `RUNTIME_FOLDER`, the folder of a runtime's files beside its statement,
  which the launcher reads by the same name.
- 7dabeb5: Machine policy has two new settings, `UpdateMode` (`off`, `managed` or `self`) and
  `UpdateChannel` (`stable` or `beta`): which versions of Qordia are fetched for the user, beside
  those installed, and where updates come from. `@qordia/protocol`'s `Policy` type has them, and
  `qordia validate` checks them. See `docs/policy.md`.
- 7dabeb5: A runtime release's statement may list the earlier versions it withdraws (`withdrawn` in
  `RuntimeRelease`), as a hole is known in them. The CLI refuses a statement that withdraws a version
  that is not earlier than its own.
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

- ebcd87a: A user's own keys for commands go before the team's, the desk's and the commands' own, and follow
  them to their other computers with their settings. Machine policy's `LockedSettings` may name a
  command, such as `qordia.launcher.show`, so users keep the key the team, the desk or its module
  gives it.
- ce2b89d: Scaffold the package and ship the generated `PlatformError` and `ErrorCode` types from
  `schemas/error.v1.json`.
- 612fc82: A module's window without a frame may be as small as 32 by 32, so a bar or a one-line toast fits:
  `ctx.window.setBounds()` and the module manifest's `window` take sizes from there. An app's
  window is still at least 200 by 150.
