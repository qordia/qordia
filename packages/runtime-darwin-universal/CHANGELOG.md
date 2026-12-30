# @qordia/runtime-darwin-universal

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
- be56eee: The runtime comes with the licences of the packages of others that it holds, each with where its source
  is, in `licenses/THIRD_PARTY_NOTICES.txt` beside its program, or in its app's resources on macOS, with
  Qordia's own licences. The About window links to them, in words that the string `aboutNotices` gives. The
  npm packages that hold WebAssembly have their own `THIRD_PARTY_NOTICES.txt`, and every npm package has
  Qordia's licences.
- f972fe4: On Windows each app window shows its user channel as a dot with the channel's number before its title,
  and the window's own menu, which opens with Alt+Space or from the dot, changes it. The taskbar keeps the
  desk's icon. The channel's name in the title and its colour on the border are off by default. A desk sets
  each with `theme.channels` in its manifest, and a user with the settings `qordia.desk.channelIcon`,
  `channelName` and `channelBorder`. An app that uses no channels leaves them out with `window.showChannel`
  in its manifest entry. See `docs/fdc3.md`.
- b260c5b: Apps minimise, maximise and restore windows: `windows.minimize`, `windows.maximize` and
  `windows.restore`, for their own windows, or for every app's with `windows.manage`. `WindowInfo.state` says
  how a window is, and the event `window.stateChanged` tells when that changes. Agents may not use them.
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

### Patch Changes

- 7f9262f: The audit record of an agent's call to a tool of an outside MCP server no longer says that the call
  failed if the server had answered it, as when the agent closed its MCP client as soon as it had the
  answer.
- 63f70b0: The desk describes its tools `open_app` and `raise_intent` to agents more plainly: which of the two opens
  an app, and that nothing is done yet when `raise_intent` answers with a list of apps. A small model such
  as `qwen3:8b` often took that list for success.
- 263314a: The runtime, its launcher and its installers have Qordia's new icon. A desk with an icon of its
  own in `platform.icon` still shows that one.

## 0.1.0-rc.3

### Patch Changes

- 263314a: The runtime, its launcher and its installers have Qordia's new icon. A desk with an icon of its
  own in `platform.icon` still shows that one.

## 0.1.0-rc.2

No changes in this release.

## 0.1.0-rc.1

No changes in this release.

## 0.1.0-rc.0

### Minor Changes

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
