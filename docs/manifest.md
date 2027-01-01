# The desk manifest (`qordia.json`)

A desk is one manifest: its branding, the apps it can launch, and how they open. The runtime
reads it at start-up, so the same runtime binary runs any desk and nothing is compiled in.
The schema is [`schemas/platform-manifest.v1.json`](../schemas/platform-manifest.v1.json). Add
`"$schema"` with its URL to get completion and checks in your editor.

## Where the runtime finds it

The runtime looks in this order:
1. `--manifest <path or URL>`, such as `--manifest examples/qordia.json` or
   `--manifest https://desks.acme.example/trading/qordia.json`;
2. a `qordia://launch?manifest=<URL>` link. Any web page can open such a link, so the
   runtime first asks the user, showing where the manifest comes from;
3. `qordia.json` next to the runtime binary;
4. `qordia.json` in the folder `desk` of the runtime's resources, where
   [an installer](cli.md#an-installer) puts it: the binary's folder on Windows, and the app's
   `Contents/Resources` on macOS.

A URL must be https, or http on `localhost`, `127.0.0.1` or `[::1]` for local development.

`--dev` starts the desk for a developer: it gets Qordia's inspector after the modules it lists, a
module granted `desk.inspect` may inspect it (see
[Inspecting the desk](modules.md#inspecting-the-desk)), and a module on this computer reloads when
it changes (see [Changing a module while the desk runs](modules.md#changing-a-module-while-the-desk-runs)).
Only an argument of its own turns it on: no `qordia://` link can, and starting a desk that already
runs does not change it.

`--headless` starts the desk without windows, for its programs on the bridge alone: see
[A desk without windows](bridge.md#a-desk-without-windows).

## A small desk

```json
{
  "$schema": "https://qordia.app/schemas/platform-manifest.v1.json",
  "platform": { "id": "acme-trading", "name": "Acme Trading", "icon": "branding/icon.png", "startWorkspace": "trading" },
  "apps": [
    { "appId": "blotter", "title": "Blotter", "type": "web",
      "details": { "url": "blotter/index.html" },
      "window": { "width": 900, "height": 600 } },
    { "appId": "chart", "title": "Chart", "type": "web",
      "details": { "url": "https://charts.acme.example/app" },
      "permissions": ["apps.launch"] }
  ],
  "workspaces": [{ "id": "trading", "title": "Trading", "apps": [{ "appId": "blotter" }, { "appId": "chart" }] }]
}
```

## Fields

| Field | Required | What it is |
|---|---|---|
| `platform.id` | yes | The desk's id: lowercase letters, digits and hyphens, starting and ending with a letter or digit. Each desk keeps its own data and storage under it. For a manifest loaded from a URL, the desk is named after this id and the manifest's origin, and the two together are at most 100 characters. |
| `platform.name` | yes | Display name for the tray, the sign-in page and prompts. |
| `platform.icon` | no | PNG icon for the tray and windows, at most 1024 pixels on a side: a path relative to the manifest, or an https URL. |
| `platform.startWorkspace` | no | The workspace to open at start-up. Without it, no app opens, and the user opens apps from the dock or the launcher. |
| `apps` | yes | The desk's apps, as FDC3 App Directory v2 records (below). |
| `workspaces` | no | Named sets of apps to open together: `{ "id", "title", "apps": [{ "appId" }] }`. |
| `auth` | no | How users sign in ([below](#sign-in)). Without it, nobody does. |
| `state` | no | How layouts and app state are kept ([below](#layouts-and-state)). |
| `modules` | no | Modules that extend the desk ([below](#modules)). Without it, the desk gets Qordia's own. |
| `categories` | no | The titles, icons and order of the groups of apps in the dock's menu ([below](#categories)). |
| `extensions` | no | Programs, in any language, that the runtime starts and that join the desk ([below](#extensions)). |
| `theme` | no | The desk's look ([below](#theme)). Without it, the desk has Qordia's default theme. |
| `windows` | no | How app windows [snap together and share one window as tabs](windows.md#settings) on Windows until the user picks: `snap` (default `true`), `snapDistance`, how near they have to be, from 4 to 48 logical pixels (default 12), and `tabs`, `tabIcons`, `tabCloseButtons` and `tabChannels` (each `true` by default). |
| `strings` | no | String packages that translate the desk's modules or change their words ([below](#strings)). |
| `team` | no | The team's defaults for settings, keys and the theme's tokens ([below](#team-defaults)). |
| `runtime.version` | no | The version of the Qordia runtime the desk is made for, exactly, such as `0.4.2`. [The CLI](cli.md#the-runtime) runs that runtime. Another runtime that opens the desk logs a warning, and runs it. |

### Apps

An app is an [FDC3 App Directory v2](https://fdc3.finos.org/docs/3.0/app-directory/spec)
record. `appId`, `title`, `type` and `details` are required. Every other AppD field is accepted
with its AppD name, so an existing AppD record works unchanged. That includes `name` and
`customConfig`, which FDC3 3.0 removed. The only exception is a plain-http URL to a remote host,
which Qordia refuses.

`type` is one of:
- `"web"`: the app opens in the desk's windows from `details.url`
  ([below](#where-an-app-loads-from)).
- `"native"`: a program on the user's computer, such as Excel, that the desk starts from `details.path` with
  `details.arguments`. See [native apps](native-apps.md) for its paths, which desks may start one, and its
  `native` field, which also says [how it gets contexts](native-apps.md#contexts-and-intents).
- `"other"`: a program that runs outside the desk, such as a Node.js service, and joins it over
  the [local bridge](bridge.md). Its `details` is `{}`. The desk never starts it, and it has no window, so it
  takes none of `window`, `session`, `protection` and `theme`, and no layout opens it. While it
  runs, other apps find it and raise its intents as they do a web app's, and it gets only the
  `permissions` its entry lists.

```json
{ "appId": "prices", "title": "Prices", "type": "other", "details": {},
  "interop": { "intents": { "listensFor": { "GetPrice": { "contexts": ["fdc3.instrument"] } } } } }
```

Other FDC3 apps see `title`, `version`, `tooltip`, `description`, `icons` and `screenshots`
as the app's FDC3 metadata. Other apps load the images, so each `src` must be an https URL
(or http on localhost), or a path relative to a manifest that came from such a URL. An app
lists at most 16 icons and 16 screenshots.

`categories` groups the app in the [dock's menu](modules.md#qordias-own-modules), such as
`["charts", "market data"]`, and `windows.apps()` gives them. An app may be in several. The desk says how
each shows in its own [`categories`](#categories).

`interop.intents.listensFor` names the intents the app handles, as in AppD:

```json
"interop": { "intents": { "listensFor": {
  "ViewChart": { "contexts": ["fdc3.instrument"], "displayName": "View Chart" },
  "GetPrice": { "contexts": ["fdc3.instrument"], "resultType": "fdc3.valuation" }
} } }
```

Each intent lists the context types it accepts, at most 32. `resultType` and `displayName`
are optional; apps that look for handlers see the `displayName`. An app handles at most 64
intents. Apps raise intents and send context types by exact name, so names must not be blank
or have spaces at either end.

Qordia adds eight fields:
- `window`: `width` and `height` in logical pixels (200 to 16384 wide, 150 to 16384 high;
  1024 by 768 by default), `resizable` (default `true`), `showChannel` and `title`.
  - `showChannel` (default `true`): whether its windows
    [show their user channel](fdc3.md#the-channel-of-a-window). An app that uses no channels sets it to
    `false`.
  - `title`: `app` (the default) for windows with the app's `title`, or `page` for windows that take the
    title of the page they show, `document.title`, in the title bar, the tab and the taskbar. A window
    follows its page at most once a second, shows at most 128 characters, and leaves out those that nobody
    sees. While its page has no title, or is on another origin than the app, as when it signs in, it has the
    app's title. So has a window that [an agent changed](agents.md), until its user goes to it.
- `session`: shares cookies, storage and sign-ins with the other apps that name the same session.
  Without it, the app keeps its own, which no other app can read, even on the same address. See
  [apps are apart](data-protection.md#apps-are-apart).
- `protection`: what its user may not take out of its windows: `capture`, `print` and `download`,
  each `allow`, the default, or `block`, and `clipboard`, where they may paste what they copy there:
  `allow`, `desk`, `app` or `block`. See
  [what leaves a window](data-protection.md#what-leaves-a-window).
- `roles`: the [roles](#roles) whose users have the app. Without it, everyone does.
- `permissions`: what the app may do beyond FDC3 and its own windows, from its own windows and
  its own origin only. It gets nothing else:
  - `apps.launch`: open windows of the desk's apps.
  - `windows.manage`: see, control and hear from the windows of every app.
  - `state.shared`: read and change the state that apps share.
  - `workspaces.manage`: save, restore, list and delete the user's workspaces.
  - `workspaces.publish`: give the team a workspace, or take one back, for a user with a role in
    `auth.roles.admins`.
  - `auth.signOut`: sign the user out of the desk.
  - `channels.manage`: put the window of any app on a user channel, or take it off.
  - `settings.manage`: see every setting of the desk and the key of each command, and give the
    user's own values and keys or take them back, as a settings page does. What machine policy
    locks stays as it is.
- `agent`: makes the app an [agent](agents.md), which a language model drives, and lists the `tools`
  it may use. What its `interop` declares is then all it hears. An intent with an `agent` of its own,
  a `description` and a `risk`, is a tool for agents. Its `endpoints` lists the
  [models and MCP servers](gateway.md) it may reach, by their ids in the desk's `agents.endpoints`.
- `auth.scopes`: the OAuth scopes the app may get access tokens for. `openid`, `profile` and `email`
  also let it know the user's id, name and email address.
- `theme.inject`: `vars`, the default, gives the app's own pages every token of the desk's
  [theme](#theme) as a CSS custom property, such as `--q-color-surface`, in the cascade layer
  `qordia.theme`, kept current as the mode changes. The page's own rules for those properties win
  if they are in no layer; a page that keeps them in layers names `qordia.theme` first, as in
  `@layer qordia.theme, app;`. `off` gives them nothing, and on Windows their `prefers-color-scheme`
  is the system's rather than the desk's.

### Categories

`categories` says how the desk groups its apps in the [dock's menu](modules.md#qordias-own-modules):

```json
"categories": [
  { "name": "orders", "title": "Orders", "icon": "./icons/orders.svg" },
  { "name": "market data" }
]
```

- `name` (required): the category as apps have it in their `categories`, in capitals or not. Each is listed
  once.
- `title`: its name for people. Without it, the menu shows `name` with a capital first letter.
- `icon`: an [icon file](#icons-in-the-dock) to show before the title.

The menu has the categories in this order. Those that apps have and the desk does not list come after them,
in the order the apps have them. One with no app for the user is not shown. A desk lists at most 64.

### Icons in the dock

The desk may give icons to its categories and, by a module's `icons`, to the buttons in the dock:

```json
"modules": [
  { "source": "@qordia/dock", "icons": { "qordia.dock.menu": "./icons/apps.svg" } },
  { "source": "@qordia/launcher", "icons": { "qordia.launcher.dock": "./icons/search.svg" } }
]
```

Each is an SVG, PNG, WebP or ICO file of at most 64 KiB: a path relative to the manifest, or an https URL.
The desk reads them as it opens. One that it cannot read is logged, and the button keeps its own icon, and
the category only its title. An icon does not take the theme's colours, so give an SVG its own for a dark
desk:

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#555" stroke-width="2">
  <style>@media (prefers-color-scheme: dark) { svg { stroke: #ddd; } }</style>
  <circle cx="10.5" cy="10.5" r="6.5" /><path d="M15.5 15.5L21 21" />
</svg>
```

An app's button shows the first of the app's own [`icons`](#apps).

A runtime older than `categories` and `icons` does not open a desk that has them.

### Modules

Modules add to the desk: its dock, launcher, notification center and intent resolver are modules,
and so is anything a company adds. Without a `modules` list, the desk gets Qordia's own, which come
with the runtime: its launcher, intent resolver, notification center, dock and settings page. With
one, it gets exactly the modules listed, so `"modules": []` gives none, except that a desk started
with `--dev` also gets Qordia's inspector. A desk lists at most 16.

The first command a module puts in the tray menu (`"tray": true`) is the desk's home: the menu leads
with it, and a click on the tray icon or starting the desk again runs it. Qordia's own modules make
the launcher the home. While nobody is signed in, both show the sign-in page instead. If the home
does not run, as before the launcher's page has loaded, a system notification says why. A desk whose
modules put no command in the tray has no home, so while someone is signed in those do nothing;
started with `--dev`, the inspector is its home. On Linux the tray icon takes no clicks, so only the
menu and a second start do.

```json
"modules": [
  { "source": "@qordia/launcher", "hotkeys": { "qordia.launcher.show": "Ctrl+Alt+Space" } },
  { "source": "./modules/channel-log", "settings": { "level": "all" } },
  { "source": "https://modules.acme.example/news/", "permissions": ["apps.launch"] },
  {
    "source": "https://registry.npmjs.org/@acme/audit/-/audit-1.2.0.tgz",
    "integrity": "sha512-…"
  }
]
```

- `source` (required): an npm package name, the path of the module's folder relative to this
  manifest (starting with `./`), or the URL of its folder. Each holds a `qordia-module.json`. With
  `integrity`, it is the path or URL of the module's `.tgz` instead. Each module is listed once.
- `integrity`: pins the module to one `.tgz`: its sha512 hash, as npm writes `dist.integrity`.
  `npm view @acme/audit@1.2.0 dist.tarball dist.integrity` prints the URL and the hash. The module
  runs only if the file matches, checked on every start, so a changed file, on the server or in
  the desk's copy, never starts. The runtime keeps a copy among the desk's local data, and loads
  the file again only when the copy does not match. [Machine policy](policy.md#modules) can run
  only pinned modules (`RequireModuleIntegrity`).
- `roles`: the [roles](#roles) whose users have the module. Without it, everyone does.
- `permissions`: the most the module may have. It gets the permissions its own `qordia-module.json`
  asks for that are also listed here, so `[]` gives it none. A module from a folder at a URL other
  than localhost must have this list, because its manifest could change after the desk listed it;
  a pinned one cannot change.
- `settings`: values for the settings the module declares, by name.
- `hotkeys`: keys for the module's commands, by command id, in place of the module's own. They
  work while a window of the desk has the keyboard; see [hotkeys](modules.md#commands-and-dock-items).
- `icons`: icons for the module's buttons in the dock, by dock item id, in place of the module's own. Each
  is an [icon file](#icons-in-the-dock). A module's `qordia-module.json` has the ids under `dockItems`.
  Those of Qordia's own are `qordia.dock.menu`, the **All apps** button, `qordia.launcher.dock`,
  `qordia.notification-center.dock` and `qordia.settings.dock`.

A pinned module's `.tgz` on a registry that wants sign-in, as most companies' do, is fetched with
the registry's token. The token is never written in the manifest: it is kept in the user's
keyring, in the entry `registry:` followed by the registry's origin, such as
`registry:https://npm.acme.example`. A token alone is sent as `Bearer`, as npm sends an
`_authToken`; a whole `Basic …` value, as for a feed that wants a user and password, is sent as it
is. The runtime sends it over https only, only for that origin's `.tgz` files, and never after a
redirect to another origin. When there is no token, or the keyring cannot be read, the `.tgz` is
fetched without one. Once the desk keeps a matching copy, it fetches nothing.

On Windows, IT or the user keeps it with `cmdkey`, which needs no administrator and asks for the
token, so that it stays out of the command history:

```
cmdkey /generic:registry:https://npm.acme.example.Qordia /user:token /pass
```

On macOS, `security add-generic-password -s Qordia -a registry:https://npm.acme.example -w`
asks for it. That line is not yet tested on a Mac, nor whether the Mac asks the user to let the
desk read it; macOS is tested with M9.

Six permissions are for modules only, and a manifest that gives one to an app is rejected:
- `intents.resolve`: answer the user's intent choices. Only the first module granted it does.
- `auth.signIn`: show the desk's sign-in page in place of the runtime's, and sign the user in (see
  [slots](modules.md#slots)). Only the first module granted it does.
- `notifications.manage`: receive the desk's notifications, and have the operating system show them. Only the first module granted it does.
- `broadcasts.intercept`: see each context apps broadcast before it is delivered, and stop it.
- `desk.inspect`: see the desk's windows, channels, contexts, listeners and modules, on a desk
  started with `--dev` only.
- `screen.reserve`: keep a strip along an edge of the primary monitor for the module's window while
  it shows, so other windows maximise beside it. Only Windows keeps one (see
  [its window](modules.md#its-window)).

### Extensions

An extension is a module whose `qordia-module.json` has a `process` in place of `main`: a program,
in any language, that the runtime starts once someone who has it is signed in, runs while the desk
is locked, and stops as they sign out or lose it. It joins the desk over its [local bridge](bridge.md) as itself, once, and has
FDC3 and the desk's events: it listens for intents and joins channels as it runs. State, tokens and
the user's name are for apps: a program that needs them is an app of `type` `other`.

```json
"extensions": [
  { "source": "@acme/pricer" },
  { "source": "./extensions/news", "roles": ["traders"] }
]
```

The runtime starts an extension again when its program ends, when it does not join the desk within
15 seconds, or when it runs on 5 seconds after its connection to the desk ended: after 1, 2 and 4
seconds, at most 3 times in 10 minutes. Then it leaves it stopped until the desk starts again. The
audit records `extension.failed` with how, each time, and `extension.stopped`.

A binary for another platform, or one in a package that is not installed, is no use here: the
runtime leaves out the extension, and says why. Machine policy that turns off the bridge
(`BridgeEnabled`) starts no extension, and none runs under `RequireModuleIntegrity`, since an
extension cannot be pinned.

Each entry is the same as a module's, but its `source` is an npm package installed beside this
manifest, or the path of a folder relative to it, never a URL or a `.tgz`: so a desk from a URL has
no extensions. Each module is listed once, in `modules` or `extensions`, and the desk has at most
16 of both. The runtime leaves out a module listed in the wrong list, and says why.

### Theme

A desk has Qordia's default theme unless its manifest names another: a package of design tokens,
images, fonts and sounds, with no code. Users pick light, dark or the system's mode, and high
contrast, when the system asks for it, wins over any of them.

```json
"theme": {
  "source": "@acme/qordia-theme",
  "mode": "system",
  "channels": { "border": true },
  "overrides": {
    "color": { "accent": { "$value": { "colorSpace": "srgb", "components": [0.04, 0.36, 0.68] } } }
  }
}
```

- `source`: an npm package name installed beside the manifest, or the path of the theme's folder
  relative to it (starting with `./`), each holding a `qordia-theme.json`. With `integrity`, it is
  the path or URL of the theme's `.tgz`, pinned and kept as a module's is. A theme is never loaded
  from the URL of a folder. [Machine policy](policy.md#modules) judges where it comes from as it
  judges a module.
- `integrity`: pins the theme to one `.tgz`, as for a module.
- `mode`: `system` (the default), `light` or `dark`: the desk's mode until the user picks theirs.
- `channels`: how app windows [show their user channel](fdc3.md#the-channel-of-a-window) until the user
  picks: `icon` (default `true`), `name` and `border` (default `false`).
- `overrides`: tokens over the theme's, in every mode, in the W3C design tokens format 2025.10.

Every window's title bar follows the mode the desk shows, and so does the colour scheme every page
prefers (`prefers-color-scheme`), except on Windows an app's with `theme.inject` `off`, which is the
system's.

A theme that holds code, does not resolve in every mode, or needs another version of the runtime
is left out: the desk shows the default theme, the user gets a notification, and the log and the
[audit records](telemetry.md) say why. A contrast below WCAG 2.2 AA is only logged.

### Strings

The desk's modules show English unless the desk has strings in the user's language: from its theme,
and from the string packages it lists, in order, each over those before it.

```json
"strings": [
  { "source": "@acme/qordia-strings-fr" },
  { "source": "./strings/trading" }
]
```

Each entry's `source` and `integrity` are as a theme's: an npm package installed beside the
manifest, the path of a folder relative to it, or with `integrity` the path or URL of a pinned
`.tgz`. A desk lists at most 20.

A package holds `qordia-strings.json` (`schemas/strings.v1.json`), which names the folder of its
strings, and in that folder one file per locale, such as `fr.json` or `fr-CA.json`
(`schemas/catalog.v1.json`). Each key is a module's id, a `.` and one of its strings' names; each
value is the text, or a plural by CLDR category:

```json
{
  "qordia.dock.apps": "Applications",
  "qordia.notification-center.clearAll": "Tout effacer",
  "acme.audit.entries": { "one": "{count} entrée", "other": "{count} entrées" }
}
```

The names of Qordia's own modules' strings, with their English, are in each module's
`src/strings.ts`.

A catalog also gives what module manifests say, which the runtime shows in the user's locale: an
id, `#title` or `#description`, for a module (`acme.audit#title`) or a setting, command, dock item
or notification action it adds (`acme.audit.retention#description`); things a module adds with the
same id share their text. A setting's id, `=` and one of its `enum` values labels that value on the
settings page (`qordia.dock.position=left`); a value with no label shows as itself.

```json
{
  "acme.audit#title": "Journal d'audit",
  "acme.audit.show#title": "Afficher le journal",
  "acme.audit.retention#title": "Conservation",
  "qordia.desk.themeMode=dark": "Sombre"
}
```

The runtime's own text is under `qordia.desk.`: the settings it declares (such as
`qordia.desk.themeMode`, with their values), the title of their group, `qordia.desk#title`
("Desk"), and these, whose placeholders it fills:

| Name | English |
| --- | --- |
| `collectDiagnostics`, `signOut`, `quit` | Collect diagnostics, Sign out, Quit (the tray) |
| `about` | About {product} (the tray and the About page) |
| `unmanaged` | {desk} (unmanaged) (the tray, where machine policy does not manage the computer) |
| `aboutDesk`, `aboutRuntime`, `aboutTheme`, `aboutNotices` | Desk, Runtime, Theme, Third-party notices (the About page) |
| `notified`, `newNotification` | {app}: {title}, New notification (system notifications) |
| `copyStays` | What you copied in {desk} cannot be pasted here. (what is pasted where a [copy may not go](data-protection.md#what-leaves-a-window)) |
| `approvalTitle` | {agent} asks for your approval (the window of an [approval](agents.md#approvals), as are the rows up to `approvalWait`) |
| `wantsApps`, `wantsWindows`, `wantsToRead`, `wantsToListen`, `wantsToShare`, `wantsToClear`, `wantsToRaise`, `wantsToOpen`, `wantsToMove`, `wantsToResize`, `wantsToFocus`, `wantsToClose`, `wantsToSave`, `wantsToReplace`, `wantsToRestore`, `wantsToNotify`, `wantsToUseOutside` | What the agent wants to do, such as {agent} wants to open {app}. The others fill {channel}, {intent}, {workspace} or {tool} |
| `anyUserChannel` | every user channel it joins (the `{channel}` of an agent that listens on the one it is on) |
| `approvalAgent`, `approvalApp`, `approvalServer`, `approvalContext` | Agent, App, Server, Type of data |
| `approvalWritten`, `approvalMore` | Written by {agent}:, and {count} more |
| `deny`, `allowOnce`, `allowUntilSignOut`, `allowUntilQuit` | Deny, Allow once, Allow until sign-out, Allow until the desk closes (on a desk without sign-in) |
| `allowsAgain`, `allowsAnyContent`, `allowsAnyWindow` | Until then, {agent} could do this again without asking., Until then, {agent} could do this again with anything it writes, without asking., Until then, {agent} could do this to any window of the desk, without asking. |
| `approvalWait` | No answer in {seconds} seconds means no. |
| `changedByAgent` | {title} (changed by {agent}) (the title of a window) |
| `onChannel`, `channelMenu`, `noChannel` | {title} ({channel}) (the title of a window), C&hannel, No channel (its [menu](fdc3.md#the-channel-of-a-window), where `&` comes before the letter that opens it) |
| `snapMenu`, `snapLeft`, `snapRight`, `snapAbove`, `snapBelow`, `leaveGroup` | Sna&p to, To its &left, To its &right, &Above it, &Below it, Leave the &group (that menu, for [snapping without the mouse](windows.md#without-the-mouse)) |
| `tabWith` | &Tab with (that menu, to make the window a [tab](windows.md#tabs)) |
| `tabStrip`, `closeTab` | Tabs, Close (what a screen reader says of the strip, and the button of a tab) |
| `tabOut`, `tabLeft`, `tabRight`, `tabOnto`, `tabClose` | Move to a &new window, Move &left, Move &right, Move to &window, &Close (the menu of a tab) |
| `agents`, `agentStopped`, `stopAgent`, `agentAllowed`, `agentRefused` | Agents, {agent} (stopped), Stop {agent}, {tool}: allowed, {tool}: refused (the tray) |
| `didNotRun` | It did not run: {error} (a command of the tray) |
| `diagnosticsAt` | Diagnostics are in {file}. They name you and this computer, and hold no token, context or document. |
| `stopped`, `stoppedWhy`, `loadAgain` | {app} stopped working, It failed several times, so the desk no longer loads it by itself., Load it again (the page in place of [an app that failed](resilience.md)) |
| `moduleStopped` | It failed several times. It comes back when you start the desk again. (a system notification titled `stopped`) |
| `hung`, `hungWhy`, `reload`, `wait` | {app} is not responding, You can wait for it, or load it again and lose what you have not saved in it., Load again, Wait (the question about an app that hangs) |
| `offline`, `offlineWhy` | The desk opened without its server, The server does not answer, so the desk is as it was when it last did. (a system notification) |
| `restarted`, `restartedWhy` | The desk started again, It had stopped working. Your windows are as the desk last saved them. (a system notification) |
| `signIn`, `cancel` | Sign in, Cancel (the sign-in page) |
| `continueInBrowser`, `signedIn` | Continue in your browser., You are signed in to the desk. |
| `whySignedOut`, `whyLocked`, `whyExpired` | Sign in to open your apps., The desk is locked, as nobody has used it for a while., Your session has ended. |

Errors, and what the desk says before its manifest loads, stay in English.

```json
{
  "id": "acme.strings-fr",
  "version": "1.0.0",
  "engine": "*",
  "name": "Acme French",
  "strings": "strings"
}
```

Users pick the language in the settings (`qordia.desk.locale`): the system's (the default),
English, or any locale the desk has strings for. A text missing in that locale comes from the more
general one (`fr` for `fr-CA`), then from English. The tray, the About page and the windows'
titles change with it, and with the user who signs in. A package that holds code or needs another
version of the runtime is left out, as a theme is. A theme whose strings are not valid is left out
whole, as one with any other file that is not valid is.

### Team defaults

A desk may name a file of its team's defaults: values for settings, keys for commands and tokens
over the theme, each over the desk's own. Users may still give settings values of their own,
unless [machine policy](policy.md#locked-settings) locks them; a locked setting has the team's
value.

```json
"team": { "source": "https://admin.acme.example/trading/team.json", "integrity": "sha512-…" }
```

- `source`: the path of the file relative to the manifest, or an https URL.
- `integrity`: pins the file, as `sha512-` and its SHA-512 hash in base64. The file is used only if
  it matches.

The file (`schemas/team.v1.json`) holds settings by id, the module's id, a `.` and the setting's
name, with the runtime's own under `qordia.desk`; keys by command; and tokens in the W3C design
tokens format 2025.10, over the manifest's `theme.overrides`:

```json
{
  "settings": { "qordia.dock.position": "top", "qordia.desk.themeMode": "dark" },
  "hotkeys": { "qordia.launcher.show": "Ctrl+Alt+Space" },
  "theme": { "color": { "accent": { "$value": { "colorSpace": "srgb", "components": [0.6, 0, 0] } } } }
}
```

The desk loads it as it starts, with its modules and theme. Machine policy must allow the place it
comes from, as for a manifest (`AllowedManifestUrls`), unless the manifest pins it with
`integrity`: a desk that opens only signed manifests uses only a pinned file. A file that cannot
be loaded, is not valid or does not match is left out: the user gets a notification, the log
says why, and so do the [audit records](telemetry.md) (`team.loaded`, `team.rejected`).

Users with one of the desk's [roles](#roles) may have a file more, over the one for everyone:

```json
"team": {
  "source": "./team.json",
  "roles": {
    "trader": { "source": "./traders.json" },
    "risk-manager": { "source": "./risk.json" }
  }
}
```

It may give only what differs. Where two of a user's roles give the same value, the role whose name
comes first in the alphabet wins. The desk loads every file as it starts, and a user who signs in, or
whose roles change, gets what theirs give. Nobody is kept from reading a file, so put nothing secret
in one.

The team's keys go before the desk's and the commands' own: a command the team gives no key loses
one the team gives another. Within the file, a value no setting allows, a key for no command, a key
another of its commands has, and tokens that do not resolve are left out and the rest applies; the
user gets a notification and the log says why.

### Sign-in

With an `auth` section, users sign in through your OpenID Connect provider before any app opens:

```json
"auth": {
  "issuer": "https://login.microsoftonline.com/<tenant id>/v2.0",
  "clientId": "<client id>",
  "scopes": ["profile", "api://trading/trades.read"],
  "session": { "idleMinutes": 15, "maxMinutes": 600 }
}
```

| Field | What it is |
|---|---|
| `issuer`, `clientId` | Your provider, and the desk's registration there. |
| `scopes` | Every scope the apps declare, so the user signs in once for all of them. |
| `redirectUri` | Where the browser comes back to: `http://localhost/callback` by default. |
| `session` | `idleMinutes` locks the desk when nobody uses the computer, and `maxMinutes` that long after sign-in. Machine policy may also end a session that the provider cannot confirm for a while (`OfflineGraceMinutes`, see [machine policy](policy.md)). |
| `roles` | The roles the desk grants the user, from the groups or roles the provider lists for them. See [roles](#roles). |

Register the desk as a public (native or desktop) client with no secret, the authorization code flow
and refresh tokens:

| Provider | Redirect address to register |
|---|---|
| Entra ID | `http://localhost/callback`, as "Mobile and desktop applications" |
| Keycloak | `http://localhost/callback` |
| Okta, Auth0, Ping | One with a port, such as `http://localhost:47800/callback`, and the same in `redirectUri` |
| Any, where loopback is blocked | `qordia://auth`, and the same in `redirectUri`. Windows only for now |

With a `session`, the provider's ID tokens must have the claim `auth_time`. In Entra ID, add it to the
desk's registration, as an optional claim of the ID token.

#### Roles

A desk can grant its users roles, from a claim of the provider's ID token that lists their groups or
roles:

```json
"roles": {
  "claim": "groups",
  "grants": {
    "trader": ["<trading group id>"],
    "risk-manager": ["<risk group id>", "<audit group id>"],
    "desk-lead": ["<desk lead group id>"]
  },
  "admins": ["desk-lead"]
}
```

- `claim`: the claim, exactly as the provider names it. `groups` by default.
- `grants`: each role and the values of the claim that grant it. A user has a role when the claim
  holds any of its values, matched exactly. A role's name is at most 64 lowercase letters, digits
  and hyphens. A desk grants at most 32 roles, each from at most 64 values.
- `admins`: the roles whose users may change the [team's layouts](storage-server.md#team-layouts-by-role)
  on the storage service. Nobody by default.

An app or a module may then list the `roles` it is for:

```json
"apps": [
  { "appId": "risk-limits", "title": "Risk limits", "roles": ["risk-manager"], "type": "web",
    "details": { "url": "https://risk.acme.example/" } }
],
"modules": [
  { "source": "@qordia/launcher" },
  { "source": "@acme/trade-desk", "roles": ["trader", "risk-manager"] }
]
```

A user with any of them has it. For anyone else the desk is as if it did not list the app or module:
no launcher, channel, intent, notification or layout shows it, and opening it fails as for an app the
desk does not have. A module with `roles` starts with the session,
so it cannot fill the [`sign-in` slot](modules.md#slots), which shows before anyone has a role.

The desk works out the roles at sign-in, and again whenever the provider sends a new ID token with
fresh access tokens. It asks for those at least every 25 minutes, so a user moved between groups has
their new roles soon after the provider knows. The windows of the apps they lost then close, and the
modules start again. A provider that sends no new ID token leaves the roles as they were at sign-in,
until `maxMinutes` at the latest. When the `roles` section changes, every user signs in again at the
next start. The desk logs each user's roles when it works them out, so IT can check the grants. Apps
do not see them.

The desk's roles decide what the desk shows, not what a service allows: a program running as the
user can change the session the desk keeps, and anyone who can fetch the manifest can read it. An
app's own server checks the user's token itself.

The provider must put the claim in the ID token:

| Provider | Setup |
|---|---|
| Entra ID | In the registration's token configuration, add the groups claim for security groups, in the ID token: it lists group object ids. A user in more than 200 groups gets none, and the desk logs a warning. Then use app roles instead, with `"claim": "roles"`, or send only the groups assigned to the application. |
| Okta | On the org authorization server, set the app's groups claim filter, and add `groups` to `auth.scopes`. On a custom authorization server, add a `groups` claim included in the ID token always. Both list group names. |
| Keycloak | Add a mapper to the client that puts the user's groups, or their realm roles, in the ID token as a list. Not yet tested. |

When the ID token has no such claim, the desk also logs a warning, and the user has no roles.

`pnpm --filter @qordia/shell dev:sign-in` runs a desk against a test provider. To try your own,
copy `examples/sign-in-desk.json` to `examples/tenant.local.json`, which git ignores, put your issuer
and client id in it, and run `dev:tenant`. [Sign-in and tokens](security/auth.md) has the details.

### Layouts and state

Every desk keeps its layouts and its apps' state on the user's computer. The `state` section changes
how, and can add a [state service](state-service.md), which brings them to the user's other
computers:

```json
"state": {
  "remote": { "url": "https://state.acme.example", "scopes": ["api://qordia-state/documents"] },
  "defaults": { "workspace": "Morning" }
}
```

| Field | What it is |
|---|---|
| `local.autosaveSeconds` | How often the open windows are saved for the next start: 5 or more, and 30 by default. |
| `local.mode` | Where the desk keeps its own copy of the user's layouts and state. `cache`, the default, keeps it in a file on the user's computer, so the desk starts without the service and keeps edits made offline until it can send them. `memory` writes none of it to disk: the desk forgets it when it quits, and gets it again from the state service. |
| `remote.url` | The state service: https, or http on localhost. |
| `remote.scopes` | The scopes of an access token for the service. They must be in `auth.scopes`, and no app may have them. |
| `remote.live` | Whether changes made elsewhere arrive at once. `true` by default. |
| `remote.kinds` | Kinds of document that go to a service of their own, each with a `url`, `scopes` and `live`: `workspace` (saved layouts), `state` (apps' state), `settings` (the user's settings, keys and default layout) and `theme`. The rest go to `remote.url`. |
| `defaults.workspace` | The team's saved workspace, for users who have no last session and no default of their own. |

This desk keeps layouts in the company's own service, and everything else in the state service:

```json
"remote": {
  "url": "https://state.acme.example",
  "scopes": ["api://qordia-state/documents"],
  "kinds": {
    "workspace": { "url": "https://layouts.acme.example", "scopes": ["api://layouts/documents"] }
  }
}
```

Each service follows the same protocol ([the state service](state-service.md)), and the one for
`workspace` also takes what admins [publish to the team](storage-server.md#team-layouts-by-role). If
one cannot be reached, the others go on. Give each service scopes of its own, whose tokens have an
audience of its own: where two services take the same token, whoever runs one can use it at the other.

Before the desk quits or signs the user out, it hides its windows and syncs once more, for at most
3 seconds, so the user's next computer has what they did last. When they log off from Windows, which
gives programs 5 seconds to end, it syncs for at most 2. Edits that have not synced by then wait on the
computer.

With `local.mode` `memory`, a desk loses what the state service does not have when it quits: how its
windows were, unless the user saved them as a workspace, edits made while the service could not be
reached, and sensitive state and users' values of `machine` settings, which never leave the
computer. Without `remote`, it loses everything. What apps store in their pages, such as cookies and
local storage, stays off the disk too, and an app forgets it when its last window closes, its sign-in
included. Apps that share a `session` forget it with the last window of any of them. Signing in to the
desk keeps a refresh token in the system's credential store, such as Windows Credential Manager.

### Where an app loads from

`details.url` is one of:
- an https URL, or http on localhost for a dev server;
- a path relative to the manifest, such as `blotter/index.html`. When the manifest is a local
  file, this names the entry page of a **static bundle folder**, which the runtime serves
  itself, so no web server is needed. The folder of the entry page is the bundle's root. It
  must be inside the manifest's folder.

Each bundle app gets its own origin (`http://app-<key>.localhost` on Windows,
`app-<key>://localhost` on macOS), so bundle apps never share cookies or storage. `<key>` is
the `appId` in lowercase, with every character other than a letter or digit replaced by `-`.
Two apps whose ids give the same key, such as `Blotter` and `blotter`, are refused.

The runtime serves only files every part of whose path is a name any system can use: not a
Windows device such as `con.js` or `com1`, nothing ending in a dot or a space, and none of
`\ / : * ? " < > |` or control characters. A request for any other gets 404, on every system.

When the manifest itself comes from a URL, relative paths resolve against that URL, as on the
web.

## Errors

A bad manifest stops the runtime with every problem it found, each with its JSON path and a
fix:

```
invalid manifest file:///C:/desk/qordia.json
the manifest has 2 problems
at apps[1].details.url: `http://intranet/app` is not https or http on localhost
  fix: use https, or http://localhost for a local dev server
at platform.startWorkspace: `trade` is not the id of any workspace in `workspaces`
  fix: use the id of a workspace in this manifest, or remove `startWorkspace`
```

A JSON syntax error or a field that does not match the schema stops the check at that point,
so fix it and run again to see any later problems.
