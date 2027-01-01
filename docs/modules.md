# Writing a module

A module is code the desk runs in a window of its own, with the permissions its manifest asks for.
The desk's dock, launcher, notification center and intent resolver are modules, and a company adds
its own the same way. A module is a folder with a `qordia-module.json` and a prebuilt ES module
script, shipped as an npm package, a folder next to the desk's manifest, or a folder at a URL. The
desk lists it in its [`modules`](manifest.md#modules). Nothing needs Rust.

```json
{
  "$schema": "https://qordia.app/schemas/module-manifest.v1.json",
  "id": "acme.channel-log",
  "version": "1.0.0",
  "engine": "*",
  "title": "Channel log",
  "main": "dist/index.js",
  "permissions": ["windows.manage"],
  "window": { "width": 480, "height": 360, "alwaysOnTop": true }
}
```

```ts
import { defineModule } from '@qordia/module';

export default defineModule({
  async activate({ fdc3, window, events }) {
    await fdc3.joinUserChannel('fdc3.channel.1');
    await fdc3.addContextListener(null, (context) => log(context));
    await events.on('app.closed', ({ window: closed }) => log(`${closed.title} closed`));
    await window.show();
  },
  deactivate() {
    flushLog();
  },
});
```

## The manifest

- `id`: lowercase letters and digits, with `.` and `-` inside. FDC3 knows the module by it, as its
  `appId`, and no app or other module of the desk may have it.
- `version`: the module's version, such as `1.2.0`.
- `engine`: the runtime versions it works with, as a range such as `^0.4.0`. A desk whose runtime
  is outside it leaves the module out, and logs why.
- `title`, and `description`: for people.
- `main`: the script, in the module's folder. It runs as a `<script type="module">` on a page of
  its own, at an origin of its own.
- `process`: in place of `main`, makes the module an extension: a program that the runtime starts,
  which joins the desk over its [local bridge](bridge.md). It has no `window`, no `contributes`
  and none of the permissions that only modules have, all of which need a page, and a desk lists
  it under [`extensions`](manifest.md#extensions).
- `permissions`: what the module may use, from the same list as apps', plus those for modules only
  (see [the manifest](manifest.md#modules)). The desk may give it fewer.
- `window`: the size and look of its window: `width`, `height`, `resizable`, `frame`,
  `alwaysOnTop`, `taskbar`, `focusable`, which a window for toasts turns off so a click on it
  leaves the keyboard with the app the user works in, and `backdrop`, which `false` keeps solid under a
  [theme](theming.md) that puts Mica or Acrylic behind module windows.
- `contributes`: what the module adds to the desk, such as `commands` and `dockItems` (see
  [below](#commands-and-dock-items)), `settings` (see [below](#settings)),
  `notificationActions` (see [below](#showing-notifications)), `interceptors` (see
  [below](#intercepting-broadcasts)) and `slots` (see [below](#slots)). Each id starts with the
  module's id and a `.`.

## Its window

The module's window opens hidden when someone signs in, or as the desk starts if it has no
sign-in, and the module's code runs then. It shows when the module calls `window.show()`, and
on Windows takes the keyboard only with `show({ focus: true })`; elsewhere, for now, showing it
does. It hides while the desk is locked, and
closes a second after the user signs out. `window.close()`, and the
user closing it, hide it. The window stays on the module's own page.

`window.monitors()` lists the monitors, the primary one first: `area` is all of one and `work`
what the taskbar leaves, with its `dpi`. They are in logical pixels at the scale of the module's
window, which is how `window.setBounds({ position, size })` reads a position, so ask again once the
window has moved to a monitor that scales differently. `setBounds` moves the window's top left
corner, resizes its content, or both, rounding to whole pixels. A module's window without a frame
has no shadow, so its content starts at its corner, and may be as small as 32 by 32, so a bar or a
one-line toast fits; an app's window is at least 200 by 150.

A window that opens a menu or a panel beside what it shows, as the dock does, gives `setBounds` its
`parts` too: the rectangles of the window that show, at most four, from its top left corner.

```js
await ctx.window.setBounds({
  position: { x: 100, y: 100 },
  size: { width: 600, height: 460 },
  parts: [
    { x: 0, y: 0, width: 300, height: 52 }, // the bar
    { x: 0, y: 60, width: 600, height: 400 }, // its menu
  ],
});
```

What is not in a part shows what is behind the window, which gets the presses there. What is in both the
old and the new place of the window holds still until the page has drawn at the new size, and then the
call resolves, so keep that part of the page where it is on the screen. With `parts: []` all of the window
shows, and holds still in the same way. This is for a window without a frame, on Windows. Elsewhere, and
under a theme with a [backdrop](theming.md), all of the window shows, and the call resolves with `false`.
A window that needs its parts under such a theme too has `"backdrop": false` in its manifest.

`window.place(where)` does both: it moves the window where `where(monitors)` says, then sets its
bounds where `where` says with the monitors as they are then. This puts a 360 by 200 window in the
middle of the primary monitor:

```ts
await window.place(([primary]) => {
  const { x, y, width, height } = primary.work;
  const size = { width: 360, height: 200 };
  return { position: { x: x + (width - 360) / 2, y: y + (height - 200) / 2 }, size };
});
```

`window.reserveEdge({ edge, thickness })`, with the `screen.reserve` permission, keeps a strip along
`edge` (`left`, `top`, `right` or `bottom`) of the primary monitor, `thickness` logical pixels deep and
at most 400, for the window while it shows, and puts the window there. Windows then leave the strip out
of every program's work area, so other windows maximise beside it, as beside the taskbar. On some
displays the system does not fit a window maximised before the strip appears: the desk fits its own two
seconds later, and another program's stays with its top under the strip until the user restores and
maximises it again ([ADR 0010](adr/0010-native-calls.md)). If the system moves the window in the two
seconds after it claims its strip, the desk puts it back, up to three times. The module may move it off
the strip, or make it larger, as the dock does for its menu, with `setBounds`: the strip stays kept. The
desk gives the strip back while the window hides, and as it closes or its page reloads;
`reserveEdge(null)` gives it back for good. It resolves with whether the desk keeps strips at all, which
only Windows does, so elsewhere place the window yourself:

```ts
const kept = await window.reserveEdge({ edge: 'left', thickness: 52 });
if (!kept) {
  await window.place(([primary]) => {
    const { x, y, height } = primary.work;
    return { position: { x, y }, size: { width: 52, height } };
  });
}
```

When the screen, the taskbar or another app bar changes, or Explorer restarts, the desk keeps the
strip again once the monitors settle, and puts the window there. If the shell refuses the strip, as
when Explorer is not running, the window lies along the edge over other windows until the shell
grants one.

`window.onMonitorsChange(changed)` calls `changed` each time what `monitors()` answers changes and
settles, within about a second, on every system: a monitor comes or goes, the resolution, the
taskbar, another app bar or a strip a module keeps changes, or a bar moves to another edge. A strip
the desk keeps again after a change may change the work area once more, which modules hear too. It
does not call `changed` for the monitors as the module starts, so place the window then, and again
from `changed`. The event is `monitors.changed`, and every module's pages hear it.

## Its context

`defineModule(definition)` runs `definition.activate(context)` once, as the window loads, and
`definition.deactivate()` once, when the user signs out or the page goes away; a page the desk
opened for a [slot](#slots) goes on as the user signs out. Outside a module's
window, such as in a test, it only returns `definition`. The context has:

- `module`: the module's `id`, `version` and `title`, the `permissions` it was
  [granted](manifest.md#modules), and the `slot` its page shows, if the desk opened it for one
  (see [slots](#slots)).
- `fdc3`: the module's own `window.fdc3`.
- `window`: `show({ focus })`, `hide()`, `setBounds()`, `monitors()`, `place()`,
  `onMonitorsChange()` and `reserveEdge()`, for its own window.
- `windows`, `events` and `workspaces`: as in [`@qordia/platform`](platform.md), for app windows.
  Opening one needs `apps.launch`, controlling any app's needs `windows.manage`, and workspaces
  need `workspaces.manage`, or `workspaces.publish` to publish one.
- `channels`: `join(instanceId, channelId)`, `programs()` and `onProgramsChange(handler)`, which need
  `channels.manage`, as in [`@qordia/platform`](platform.md#what-a-window-says).
- `auth`: `getSession()`, the session now, or `null` on a desk users do not sign in to;
  `signOut()`, which needs `auth.signOut`; `onSessionChange(handler)`; and `signIn()` and
  `cancelSignIn()`, for the module that shows the sign-in page (see [slots](#slots)).
- `intents`: `onChoose(handler)`, which needs `intents.resolve`, makes the module the desk's
  intent resolver: see [below](#resolving-intents).
- `notifications`: see [below](#showing-notifications).
- `commands` and `dock`: see [below](#commands-and-dock-items).
- `settings`: see [below](#settings).
- `state`: any JSON that the module keeps for the user: see [below](#state).
- `theme`: the desk's look, and the user's mode, as in
  [`@qordia/platform`](platform.md#the-desks-look).
- `strings`: the module's strings in the user's locale: see [below](#its-strings).
- `deskSettings`: every setting of the desk and the key of each command, and the user's own, as a
  settings page shows them, which needs `settings.manage`: `settings` in
  [`@qordia/platform`](platform.md#the-desks-settings).
- `interceptors`: `handle(id, handler)`, which needs `broadcasts.intercept`: see
  [below](#intercepting-broadcasts).
- `inspector`: `snapshot()`, which needs `desk.inspect`, on a desk started with `--dev`: see
  [below](#inspecting-the-desk).

A module gets no access tokens and nothing of the user. Every call rejects
with a `QordiaError`. One the module lacks a permission for rejects with `permission_denied`, whose
message names the permission and the file to add it to: the module's `qordia-module.json`, or the
desk's `qordia.json` when the desk's entry for the module leaves it out.

## Resolving intents

The module granted `intents.resolve` first asks the user each choice the desktop agent leaves to
them:

```ts
await intents.onChoose(async ({ requester, context, choices }, cancelled) => {
  // Show the choices; resolve with the index of the user's pick, or null when they cancel.
});
```

Each choice names its intent and app, and its open window, if any: its `ordinal` among the app's
windows, its user `channel` and whether it is `focused`. `cancelled` aborts once the choice no
longer waits: the app that raised it closed, reloaded or raised another, the user closed the
module's window, or the module unsubscribed. A choice raised before any resolver listens waits up to ten seconds for one.
Qordia's own resolver, `@qordia/intent-resolver`, is such a module. Its `layout` setting is `list`
(the default), which shows each choice's app over where it would open, or `compact`, which puts
both on one line, so more choices fit. A change applies from the next choice.

## Showing notifications

`ctx.notifications.create` shows a notification, as in [`@qordia/platform`](platform.md#notifications).
The module granted `notifications.manage` first is the desk's notification center: it is given each
notification the desk's apps and modules create, to show the user.

```ts
await notifications.onCreated(({ app, title, body, context, actions, metadata }) => {
  // Show it; a button raises its intent with its context, or the notification's, and metadata.
});
```

`actions` are the buttons the notification asked for, then those that modules contribute in
`notificationActions` for its context's type. Until the center listens, each notification waits
up to ten seconds, and sixteen at most, before the operating system shows it.

`notifications.showOnSystem(notification)` has the operating system show a notification, such as
one the center was given, without its buttons and under the sender's name it gives, or only that
name while the desk is locked. It
resolves with whether the system shows it, as it shows five in ten seconds at most. The center
chooses that text, so `notifications.manage` lets a module put any text, under any sender's name,
in a system notification: grant it only to a module you trust as much as the desk.

Qordia's own center, `@qordia/notification-center`, shows up to three in a corner of the primary
monitor, and moves them there again once the monitors change and settle, which, like a change of
scale, does not show the window again once the user has closed it. A button raises its intent with
the notification's metadata, so the handler's `metadata.source` is the center module, and its
`traceId` and `custom` are the notification's. Its dock item and its command
`qordia.notification-center.history` show the history panel: the session's last fifty notifications,
less those the user closed or acted on. The panel takes the keyboard, and closes with Escape or once
the user goes to another window. Its settings:

| Setting | Values | Default | What it does |
|---|---|---|---|
| `durationSeconds` | 1 to 3600 | 8 | How long each notification shows in the corner. |
| `position` | `bottom-right`, `bottom-left`, `top-right`, `top-left` | `bottom-right` | The corner the notifications show in. They move there as it changes. |
| `sound` | `true`, `false` | `true` | Whether each toast it shows in the corner plays the theme's notification sound, when the theme has one. One that comes while the history is open, and the system's notifications, stay silent. |
| `toasts` | `desk`, `os` | `desk` | Where new notifications show. With `os`, the operating system shows them, and the corner the ones it cannot. The history keeps them either way. |

## Commands and dock items

A module contributes commands, which people run, and dock items, buttons that run a command:

```json
"contributes": {
  "commands": [{ "id": "acme.audit.show", "title": "Show audit log", "hotkey": "Ctrl+Shift+A" }],
  "dockItems": [{ "id": "acme.audit.dock", "title": "Audit", "icon": "icon.svg",
    "command": "acme.audit.show" }]
}
```

The module handles its own commands, and any module runs any command:

```ts
await commands.handle('acme.audit.show', () => window.show({ focus: true }));
await commands.execute('acme.audit.show'); // From a dock, say.
```

`execute` resolves once the command's module is told, and rejects with `unavailable` when it does
not handle the command now, as before its page has loaded. Nothing runs while the desk is locked.
A command with `"tray": true` is in the desk's tray menu, in the desk's order, above Sign out and
Quit. The first is the desk's [home](manifest.md#modules). Picked while nobody is signed in, one
shows the sign-in page instead.

A command's `hotkey` runs it while someone is signed in and one of the desk's windows has the
keyboard. Only then does the desk take the key from the system, and it gives the key back a tenth
of a second after the keyboard goes to another program, where the key then does what it always
does. Inside the desk the key is the command's, so the apps in its windows do not get it: where
people need Ctrl+Space to switch their input method or for an editor's completion, the desk gives
the command another key (`modules[].hotkeys` in its manifest), or its
[team's defaults](manifest.md#team-defaults) do. Each user may give a command a key of their own on
a settings page: it goes before the desk's and the team's and follows them to their other
computers, unless [machine policy](policy.md#locked-settings) locks the command's key. A key the system refuses, as when
another program or desk has it, is logged once, and the desk asks for it again for two seconds and
each time it gets the keyboard. macOS has no F21 to F24, and on Linux without X11 there are no
hotkeys.

`commands.list()` gives every module's commands, each with its module's id and title
(`moduleTitle`), and `dock.items()` the dock items, lowest `order` first, for a dock to show. An item's `icon` is an SVG, PNG, WebP or ICO file of at most 64 KiB,
which the desk reads as it loads the module and gives as a `data:` URL; an icon it cannot read is
left out and logged. The desk may give an item [another icon](manifest.md#icons-in-the-dock). The test
desk reads no icons.

`dock.categories()` gives a module with `apps.launch` the categories of the apps that `windows.apps()`
lists, in the order to show them, each with its `title`, the ids of its `apps` and its `icon`, if it has
one.

## Settings

A module declares its settings, each a `string`, `number`, `integer` or `boolean` with a
`default`, and for people a `title` and `description`. `enum`, `minimum` and `maximum` limit the
values it takes. A name starts with a letter or digit and has at most 64 letters, digits, `.`, `-`
and `_`:

```json
"contributes": {
  "settings": {
    "seconds": { "type": "integer", "default": 8, "minimum": 1, "title": "Seconds shown" }
  }
}
```

The desk may set its own value in its entry for the module (see
[the manifest](manifest.md#modules)), its [team's defaults](manifest.md#team-defaults) a value over
that, and each user theirs:

```ts
const seconds = await settings.get<number>('seconds'); // The user's, the team's, the desk's or the default.
await settings.set('seconds', 12); // Rejects with `invalid_input` for a value it does not allow.
await settings.set('seconds', null); // The team's or the desk's value again.
await settings.onChange('seconds', (value) => restart(value));
```

A user's values are theirs alone, and follow them to other computers through the desk's state
service. `onChange` hears of each new value, also one set on another computer. A setting that
depends on the computer, as on its screens, declares `"scope": "machine"`: a user's value of it then
stays on the computer they set it on, and is still theirs alone, unlike state in the `machine`
scope, which everyone on the computer shares. A module that changes a setting's scope leaves its
users' values behind, so each takes the desk's value until they set it again. A module reads and
sets only its own settings, and only while someone may use the desk; a settings page with
`settings.manage` reads and sets every module's, through `deskSettings`.

IT may lock a setting by its id, the module's id, a `.` and its name, such as
`acme.toasts.seconds` (see [locked settings](policy.md#locked-settings)). Then `get` has the
team's value, the desk's or the default, and `set` rejects with `permission_denied`, its `details.lockedBy`
`policy`.

## State

What the user picks for a module is best a setting, which the desk can give a value and policy can lock.
For anything else, such as a list or what the user did last, a module keeps state, which needs no
permission:

```ts
await state.set('seen', ['news-1', 'news-2']);
// With the value now, or null, and each time it changes.
await state.subscribe('seen', showSeen);
```

`get`, `set`, `delete` and `subscribe` are as an app has them in
[`@qordia/platform`](platform.md#state), with the same limits: 64 keys, and 64 KiB of JSON for a value.
Only the module reaches its state, and it shares none, so there is no `scope`. The state is the
signed-in user's, and follows them to their other computers if the desk has a
[state service](state-service.md), unless it was set with `{ sensitive: true }`. The program of an
[extension](manifest.md#extensions) has the same `state` from `@qordia/node`. A page can still save in
`deactivate` as its user signs out. One that shows the `sign-in` or `splash` slot has no state, and its
calls reject with `unauthenticated`.

## Intercepting broadcasts

A module granted `broadcasts.intercept` may see each context an app broadcasts before any app gets
it, and stop it. It names each interceptor in its manifest, with an `order` that puts lower ones
first:

```json
"contributes": {
  "interceptors": [{ "id": "acme.audit-log.broadcasts", "on": "fdc3.broadcast", "order": 100 }]
}
```

and handles it on its page:

```ts
await interceptors.handle('acme.audit-log.broadcasts', ({ source, channelId, context }) => {
  log(source.appId, channelId, context.type);
  return { action: 'pass' }; // or { action: 'block', reason: 'not during the close' }
});
```

While a handler listens, the desk holds each app's broadcast until the interceptors that listen
have answered, lowest `order` first. A context goes on unchanged, with its metadata, as FDC3
requires; one blocked reaches no app, and the app that sent it gets `AccessDenied`. The app's later
requests wait behind its held broadcast, so it is answered in the order it asked, and a broadcast
held when its app closes or loads again reaches nobody.

Each interceptor has one second to answer. A broadcast has three seconds from when its app sent
it, so one that waited behind the app's earlier broadcasts may go on before every interceptor is
asked: an interceptor that blocks should answer fast. A handler that throws, runs out of time or
whose page goes lets the broadcast through. After three timeouts in a row, an interceptor is no
longer asked until the module handles it again, as its page does when it loads again. When a page
handles one interceptor more than once, the first answer counts. A desk runs at most eight
interceptors on a broadcast.

[`examples/modules/audit-log`](../examples/modules/audit-log) is such a module: it logs each
broadcast and lets it through, and `pnpm dev:audit` runs it on a desk.

## Slots

A module may show some screens of the desk in place of the runtime's own, by naming them in
`contributes.slots`. For each slot, the first module in the desk's order that fills it shows it;
with none, the runtime's own screen shows.

- `sign-in`: where the user signs in, as the desk starts with nobody signed in, after they sign
  out, and while the desk is locked. It needs `auth.signIn`, which only the first module granted it
  has, and a desk that does not grant it shows the runtime's sign-in page. The page signs in with
  `ctx.auth.signIn()`, which opens the identity provider in the system's browser and resolves once
  the user has signed in, gives up with `ctx.auth.cancelSignIn()`, and hears the session change with
  `ctx.auth.onSessionChange()`. Signing out of a locked desk also needs `auth.signOut`.
- `splash`: what shows while the desk starts, in place of the theme's splash, until its first layout
  shows or sign-in is due, and for ten seconds at most.
- `empty-workspace`: what shows while the user's workspace has no app window open, as once they
  close the last one.

For `sign-in` and `splash`, the desk opens a window of the module when the slot is due, shows it at
the front once it has opened, and closes it after; `ctx.module.slot` names the slot the page shows.
Such a module runs only in those windows, when nobody may be signed in, so it contributes nothing
but these two slots and asks for no permission but `auth.signIn` and `auth.signOut`, or the desk
refuses its manifest. Its page has the desk's strings and look and hears the session change, but
calls that need someone signed in, such as for settings or app windows, are refused until then,
and `deactivate` does not run as the user signs out. The page may hide its window, and the user
closing it hides it too; the desk shows it again when the slot is due again, as when the user
clicks the tray icon. If the window does not open, or closes while the slot is due, the runtime's
own screen shows instead until the next sign-in.

The `empty-workspace` module is an ordinary module, with a window of its own: the desk shows it
when the workspace has no app window open, and hides it once one opens. It does so only when that
changes, so the module may hide or show its window itself in between.

```json
{
  "id": "acme.brand",
  "version": "1.0.0",
  "engine": "^0.4.0",
  "title": "Acme",
  "main": "index.js",
  "permissions": ["auth.signIn"],
  "window": { "width": 420, "height": 520, "frame": false },
  "contributes": { "slots": ["splash", "sign-in"] }
}
```

```ts
export default defineModule({
  activate({ module, auth }) {
    const button = document.querySelector<HTMLButtonElement>('#sign-in');
    if (button !== null && module.slot === 'sign-in') {
      button.hidden = false;
      button.onclick = () => auth.signIn().catch((error: unknown) => showWhy(error));
    }
  },
});
```

The title bar of app windows is not yet a slot.

## Inspecting the desk

On a desk started with `--dev`, `ctx.inspector.snapshot()` answers a module granted `desk.inspect`
with what the desk is doing:

- `windows`: the open app windows, as `windows.list()` gives them;
- `modules`: the modules the desk loaded, each with the permissions it was granted, its window's
  instance and whether it shows, and `leftOut`: why each one it could not load was left out;
- `channels`: the user channels, then the app and private channels, each with the latest context
  of each type on it and that context's metadata. The contexts in one snapshot add up to 1 MiB
  at most: past that, a context is `null`, with its type and size kept, and its metadata keeps
  only what the desk gave it, as what its app said about it counts towards its size;
- `instances`: each app and module instance connected to FDC3, with its user channel and its
  context, intent and event listeners;
- `activity`: the last 64 things that happened, oldest first: each FDC3 message an instance sent
  (its type, and its intent, context types and channel), with why the desk refused it if it did;
  connections and their ends, and each reload as a new connection; user channels set for an
  instance; events, with whom they went to; each broadcast an interceptor blocked, each
  interceptor that did not answer in time, and those not asked before a broadcast's time ran out;
  and each module reloaded because it changed. The same
  thing again only counts on its entry, so a window dragged across the screen takes one. A new
  session starts with none, and the desk notes nothing without `--dev`.

On any other desk it rejects with `permission_denied`, as no manifest grants what only a
developer's desk allows, and while nobody is signed in it rejects with `unauthenticated`.

## Its look

`@qordia/ui-kit` gives Qordia's own modules their look and controls, and any module or app may use
it:
- `adoptKit(css)` styles the page, then adds the page's own `css`, if any.
- `pickList(items, label, onPick)` is a list to pick one item from, by mouse or keyboard.
- `moveByKeys(list, buttons)` has the up and down arrow keys, Home and End move between the `buttons` in
  `list`, as they do in a pick list.
- `toast({ from, title, body, actions, close }, onClose)` is a notification's card, whose close
  button is named `close` for screen readers.
- `button(text, className, onClick)` is a button. The class `q-flat` gives it no border, and a
  background on hover and focus.
- `closeButton(label, onClose)` is a ×, named `label` for screen readers, such as `Close`.
- `serially(task, onError)` answers a function that runs `task` once at a time, and once more for
  the calls made while it ran, as when a page redraws after each event.
- `redraw(parent, children)` puts `children` in place of `parent`'s, and gives the keyboard back to
  the new element with the `data-key` of the one that had it; `focusKey(parent, key)` gives it to
  the element with that `data-key`.
- `onScaleChange(changed)` calls `changed` when the page's scale changes, as when its window moves
  to another monitor.
- `failures(who)` answers how to log what `who` could not do: `failures('the dock')('hide')` is an
  error handler that logs "Qordia: the dock could not hide" and the error.
- `tokenVar(token)` is the CSS value of one of the desk's
  [theme tokens](platform.md#the-desks-look), with the kit's fallback: `tokenVar('color.border')`
  is `var(--q-color-border, GrayText)`. `cssVar(token)` in `@qordia/theme` gives the property alone.

Its colours, fonts, spacing and corners are the desk's theme's. On a page without the desk's theme,
such as an app's with `theme.inject` off, they are the system's colours and the default theme's
sizes. While the theme shows a backdrop behind module windows, such as Windows 11's Mica, a module
page's root element has `data-q-backdrop`, naming it, and the kit leaves the page's background
clear for it; otherwise the kit paints it. A module that paints its page's background does so only
under `:root:not([data-q-backdrop])`; a part that the page scrolls under, such as a sticky header,
keeps its own.

## Its strings

A module gives its own strings, English at least, to `defineModule`, and shows each with
`ctx.strings.text(name, values)`:

```ts
export default defineModule({
  strings: {
    en: { title: 'Audit log', entries: { one: '{count} entry', other: '{count} entries' } },
  },
  activate(ctx) {
    heading.textContent = ctx.strings.text('title');
    summary.textContent = ctx.strings.text('entries', { count: rows.length });
  },
});
```

`ctx.strings.text` takes only the names of the English strings, so a misspelt name does not
compile.

The desk's [theme and string packages](manifest.md#strings) may give a module strings in other
locales, or other English ones, under its id and the name, such as `acme.audit.title`. Each string
comes from the first locale of the user's chain that has it, such as `fr-CA`, `fr`, then `en`, the
desk's before the module's own at each. `{name}` placeholders are filled from `values`, a number as
the user's locale writes it, and a plural (`zero`, `one`, `two`, `few`, `many` and `other`, as CLDR
names them) takes the form the string's locale has for `values.count`. A name with no string shows
as itself, with a warning in the console. `ctx.strings.locale` is the locale the page shows, and
`ctx.strings.dir` the direction its script runs in; the page's root element gets both as `lang` and
`dir` before `activate` runs. `ctx.strings.userLocale` is the user's own, such as `en-GB`, the
first of the chain, which dates and numbers follow though no strings may be in it:
`new Intl.DateTimeFormat(ctx.strings.userLocale)`. The user picks the locale with the setting
`qordia.desk.locale`, `system` by default, and the module's page loads again when it changes. On a
desk that gives no strings, a module shows its own. `@qordia/i18n` gives the same lookup to any page,
with `createStrings(chain, given, own)`, and `direction(locale)` the direction alone. Qordia's own modules keep their English strings in each
module's `src/strings.ts`, the names a string package translates.

## Qordia's own modules

The runtime comes with Qordia's own modules, so a desk lists `@qordia/launcher`,
`@qordia/intent-resolver`, `@qordia/notification-center`, `@qordia/dock`, `@qordia/settings` or
`@qordia/inspector` with nothing installed. They come before a package of the same name in a
`node_modules` folder above the desk's manifest, as on a shared computer another user may have put
that one there. On a desk started with `--dev`, the one in `node_modules` comes first. To run another
version of one, pin its `.tgz` ([Modules](manifest.md#modules)). A desk that lists the modules it
wants and leaves one out runs without it; none of them needs another. Only the inspector comes
unlisted, on a desk started with `--dev`.

`@qordia/dock` is a bar over other windows that floats, or lies along an edge of the primary monitor.
The user drags it by the grip at its start, to any monitor. Let go with the pointer at an edge of the
primary monitor, it goes along that edge, and dragged off, it floats again; an outline shows when
letting go takes it elsewhere. With the keyboard, the arrow keys on the grip move it. It floats where the
user left it when the desk starts again, on that computer. While the monitor it was on is not there, it
shows on the primary one. A desk whose `state.local.mode` is
[`memory`](manifest.md#layouts-and-state) forgets the place as it quits.

On a desk that gives its apps [`categories`](manifest.md#apps), the dock starts with an **All apps** button.
It opens a menu of every app by name, under its categories: in the order, and with the titles and icons,
that the [desk gives them](manifest.md#categories), and last, under Other, the apps with none. Pressing an app there does what its button in the dock does, and the pin beside
its name pins it. An app in a category has a button in the dock only while it is pinned or open, so a desk
of many apps keeps a short dock. The menu opens away from the dock's edge, or as a panel of its own under a
floating dock, or over it where there is no room. Escape closes it, as picking an app, a press elsewhere and going to
another window do.

The dock has one button for each of the other apps, open or not. A line under the button says that the
app is open, a longer one that it has several windows. Pressing the button opens the app, or brings its
window to the front. If the app has several, they show beside the button, each with its number and its
user channel, with a **+** that opens another. A right click, or the menu key, shows them for one window
too, with a button that pins the app, also for an app that is not open. Escape hides them, as going to
another window does. Pinned apps come first in the dock, after its menu, in the order the user pinned
them. The pins go with the user to their other computers if the desk has a [state
service](state-service.md); if two of those change them while apart, the later change wins. Then come
the desk's dock items, and last, on a desk users sign in to, a power tile if the dock is granted
`auth.signOut`. Pressing it shows a Sign out button, which signs the user out; Escape, pressing the tile
again, or going to another window hides it. The launcher and the settings page have a dock item each, as
the notification center does. A user's `position` and `reserve` stay on the computer they set them on.
Its settings, each of which applies as it changes:

| Setting | Values | Default |
|---|---|---|
| `position` | `left`, `right`, `top`, `bottom`, or `floating`: a bar as long as its buttons need, near the top of the primary monitor until the user moves it. Dragging the dock to an edge or off it sets it, unless machine policy locks it | `floating` |
| `size` | `small`, `medium` or `large` buttons: a dock 44, 52 or 60 pixels deep | `medium` |
| `reserve` | `true` keeps its edge on Windows, with `screen.reserve` granted, so windows maximise beside it; not while it floats or hides | `false` |
| `autoHide` | `true` slides it off its edge while the pointer is elsewhere and another window is active, leaving 4 pixels for the pointer to find, and back when it gets the keyboard; not on an edge beside the taskbar or another monitor, where it stays | `false` |
| `showMenu` | `false` leaves out the menu, so that each app has a button whatever its categories | `true` |
| `showApps` | `false` leaves out the apps that are neither pinned nor open. The menu still has them | `true` |
| `pinning` | `false` leaves out the pin buttons, and the pinned apps are no longer first | `true` |
| `markUnavailable` | `false` shows the [native apps](native-apps.md) that cannot start on this computer like the others, not dimmed and with no reason in their names. The user is still told as they open one | `true` |
| `showWindows` | `false` makes the dock a launcher only: it does not say which apps are open, leaves out [programs that joined the desk](bridge.md), and a button always opens another window | `true` |
| `showChannels` | `true` puts a ring after each window's button, in its channel's colour with its number in it, or after the app's button if that has one window. Pressing the ring shows the channels to put the window on. Programs that joined the desk have a ring too. A desk that runs on macOS turns it on, as windows have no channel menu there | `false` |
| `showTools` | `false` leaves out the modules' dock items | `true` |

```json
{ "source": "@qordia/dock", "settings": { "position": "top", "reserve": true } }
```

A dock that keeps no edge places itself again, shown or not, once the monitors change and settle,
within about a second: a monitor comes or goes, the resolution, the taskbar or another app bar
changes, or a bar moves to another edge. On Windows it also does so at once as the screen or its
work area changes size. The desk moves a dock that keeps its edge. It shows an app's first icon, or
the first letter of its title when it has none or it does not load. It has no taskbar button: its
command `qordia.dock.show` puts it back after the user closes or minimises it, and gives it the
keyboard. `qordia.dock.open-menu` does so too, and opens the menu, if the dock has it, with the keyboard on
its first app. The desk may give either a key, by the module's `hotkeys`. The **All apps** button is the
dock item `qordia.dock.menu`, so another dock on the desk shows it as well, and it opens this one's menu.

A program that joined the desk, such as a [native app that speaks
FDC3](native-apps.md#a-program-that-speaks-fdc3), makes its app show as open. The dock cannot bring a program
to the front, so if an app has several programs, it shows them as numbers that cannot be pressed. An app that
the desk cannot open, of `type` `other`, has a button only while its program is there.

It shows only what the desk grants it: without `apps.launch` it has no app tiles and shows each
window by its first letter, without `windows.manage` no open windows, and without `channels.manage` each
window's ring only shows its channel. Programs need both. Any module with the same
permissions (`apps.launch`, `windows.manage`, `channels.manage`, `auth.signOut` and
`screen.reserve`) can be the desk's dock in its place.

`@qordia/launcher` is a search box near the top of the primary monitor. As the user types, it lists
the desk's apps, the user's saved workspaces and the other modules' commands whose names hold what
they typed, and says how many there are. Enter opens or runs the first, the arrow keys move between them, and Escape, or going
to another window, hides it. Its command `qordia.launcher.show`, first in the tray menu and on
Ctrl+Space, shows it.
It also saves the desk's windows as a workspace, under a name the user types, and deletes the user's
own workspaces ([how](save-state.md#save-a-layout-under-a-name)). Escape goes back a step there.
It asks for `apps.launch` and `workspaces.manage`, and lists apps and workspaces only where the desk
grants them. Its settings `searchApps`, `searchWorkspaces` and `searchCommands`, all `true` by
default, leave each kind out with `false`, and `searchWorkspaces` leaves out saving and deleting too;
its search box says what it searches, and a change applies the next time it shows.

`@qordia/settings` is the desk's settings page, with the theme's logo. Its Settings tab lists every
setting of the desk, the desk's own first, then each module's under the module's title, each with a
control drawn from its declaration, so a module's settings need no code of their own: a box for a
`boolean`, a list for an `enum`, a field for a number within its `minimum` and `maximum`, or for
text. Its Shortcuts tab lists each command under its module with its key, which the user types,
such as `Ctrl+Shift+K`: pressing it would run the command that has it, as the desk takes its keys
from the system. Each says where its value comes from, the default, the desk, the user's team or
the user, and Reset takes the user's own back. What machine policy locks
shows as locked and cannot be changed. Its command `qordia.settings.show` is in the tray menu, and
lists everything again as it shows. It needs `settings.manage`; any module with it can be the
desk's settings page in its place.

`@qordia/inspector` shows a developer [the desk as it is](#inspecting-the-desk): its windows,
modules, channels with their contexts, listeners and activity, read again each second while its
window shows. Each context's JSON shows once it is opened. A desk started with `--dev` gets the
runtime's own after the modules it lists, with only `desk.inspect`, unless it lists the package or a
module whose id clashes with `qordia.inspector`, so a desk with no other tray command has it as its
home. Any other desk that lists it shows only why it cannot read the desk. Its command
`qordia.inspector.show` is in the tray menu. It needs `desk.inspect`.

## Changing a module while the desk runs

On a desk started with `--dev`, the runtime checks the `main` and the `qordia-module.json` of each
module whose files are on this computer every half second: one in a folder the desk lists, a
package in `node_modules`, or one of Qordia's own. Once `main` has changed, and stayed the same for
one check so that a build has finished writing it, the module's window hides and loads its page
again, as a new page starts: `activate` runs again, and what the old page listened to or handled
has gone. A file that is missing or empty, as while a build writes it, counts as no change, and
while the desk is locked or nobody is signed in, changes wait. Only `main` is checked, so a module
split into more files reloads when its `main` is written. A changed manifest applies only once the
desk starts again: until then the desk keeps its permissions, window and contributions, which the
log and the inspector's activity say.

## Testing

[`@qordia/testing`](fdc3.md#testing-apps-without-the-runtime) runs modules on the real runtime,
compiled to WebAssembly:

```ts
import { createDesk } from '@qordia/testing';

import manifest from '../qordia-module.json';
import auditLog from './index';

const desk = await createDesk(deskManifest, { modules: [{ manifest, definition: auditLog }] });
const { fdc3 } = await desk.connect('blotter');
```

Each module is on the desk as if its package were installed, with no ceiling. Its window opens as
the desk starts, and `createDesk` resolves once every module has activated, or rejects with the
error of one that failed. `{ dev: true }` starts the desk as `--dev` does, and
`{ locked: ['acme.toasts.seconds'] }` has machine policy lock the settings and keys it names.
`{ strings: { fr: { 'acme.audit.title': 'Journal' } }, locale: 'fr-CA' }` gives the desk strings,
as its string packages would, on a system in that locale; when the locale changes, a module's page
is deactivated and starts again, as in the runtime. The desk starts with one monitor of 1920 by 1080 at 96 dpi, with no taskbar. `desk.setMonitors(monitors)` changes them, the
primary one first, in physical pixels as the system has them, and lets the change settle, so
modules hear it as they do in the runtime, though a strip a module keeps leaves the test desk's
work area as it is.
