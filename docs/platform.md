# The platform SDK

`@qordia/platform` adds to FDC3 what it leaves out: the desk's windows, its user, state that apps keep,
workspaces, notifications, its look, its settings, the tools of its agents, and their way to models. `@qordia/react` has hooks for FDC3, windows and the look. Every call is async, and needs only the
runtime and npm. `pnpm reference` builds the full reference into `docs/api`.

```ts
import { events, windows } from '@qordia/platform';

const { position, size } = await windows.current();
// Right beside this window.
await windows.open('ladder', { position: { x: position.x + size.width, y: position.y } });
await events.on('app.closed', ({ window }) => console.log(`${window.title} closed`));
```

```tsx
import { useFdc3Context } from '@qordia/react';

function Ticker() {
  const instrument = useFdc3Context('fdc3.instrument');
  return <h1>{instrument?.context.name ?? 'Pick an instrument'}</h1>;
}
```

An app controls its own windows. It needs `apps.launch` in its
[manifest permissions](manifest.md) to list the desk's apps (`windows.apps()`, as FDC3
`AppMetadata` with each app's `categories`) and open windows,
and `windows.manage` to list, control and hear of other apps'.

`windows.open()` also starts [native apps](native-apps.md#open-one-from-an-app), programs on the computer with
windows of their own. It then resolves with a `StartedApp`, which has `native: true`, in place of a window.

## Open an app at a route

An app with several views, each at an address of its own, opens a window at one of them with `route`:

```ts
const { instanceId } = await windows.open('orders', { route: '/orders/today' });
// Two more views of the same app, as tabs of that window.
await windows.open('orders', { route: '/orders/history', tabWith: instanceId });
await windows.open('orders', { route: '?view=limits', tabWith: instanceId });
```

A route is what a link on the app's first page would have: a path, a query or a fragment, of at most 2,048
bytes. It stays on the scheme, host and port that the app loads from. An app from
[the desk's own folder](manifest.md) has one page, so its routes begin with `?` or `#`. Any other route is
refused with the code `invalid_input`. An app with `apps.launch` opens its own routes. For those of another
app it needs `windows.manage` too, and [agents](agents.md) open none.

The window comes back at its route when the desk opens again and in saved workspaces, wherever its user went
in the app since: [keep that yourself](save-state.md#save-what-an-app-shows) if it matters. A route is part
of the layout, which a storage service gets and a team may share, so put no token or other secret in it.

Three windows of one app have one name, the app's. To tell them apart, have each take the title of its page,
with `"window": { "title": "page" }` in the app's manifest entry:

```ts
document.title = 'Orders of today';
```

[The manifest](manifest.md) has the rules. The new title is for the user alone: `windows.list()`, the dock and
other apps still have the app's.

## What a window says

Each window says which user channel its app is on, as `channel`, or `null`, and its
`window.channelChanged` event tells when that changes. With `channels.manage`, an app or a module
puts any app's window on a user channel, or with `null` on none, as a channel picker does:

```ts
import { channels, windows } from '@qordia/platform';

const blotter = (await windows.list()).find((window) => window.appId === 'blotter');
if (blotter) await channels.join(blotter.instanceId, 'fdc3.channel.2');
```

The app hears of it as if it had joined the channel itself. A window still opening starts there.

Programs on the [bridge](bridge.md), such as a [native app that speaks
FDC3](native-apps.md#a-program-that-speaks-fdc3), have no window in `windows.list()`. `channels.programs()`
lists them for a channel picker, each with its `instanceId`, `appId`, `title` and `channel`, and
`channels.join` takes one too. `onProgramsChange` calls its handler when one joins, leaves or changes channel:

```ts
const show = async () => render(await channels.programs());
await channels.onProgramsChange(show);
await show();
```

Both need `channels.manage`.

Each window also says which others it is [snapped to](windows.md), by their ids, as `snapped`, and which
are tabs of the same window, in their order and itself among them, as `tabs`. Its `window.arranged` event
tells when either changes. `windows.snap` and `windows.unsnap` snap a window to another and take it out of
its group, `windows.tab` and `windows.untab` make it a tab of another and take it out again,
`windows.open` opens one so with `snapTo` or `tabWith`, and `windows.move` moves the group with
`{ group: true }`. [Snapped windows and tabs](windows.md#in-an-app) says how.

`windows.minimize`, `windows.maximize` and `windows.restore` do what the buttons of a window's title bar
do. `state` says whether a window is `normal`, `minimized` or `maximized`, as is one that shows its page
on the full screen, and its `window.stateChanged` event tells when that changes, whoever does it. The
windows that a window is snapped to are minimised and come back with it, also those that the app may not
control. `shown` is `false` for a window that is minimised, [hidden](#hide-a-window) or behind another tab.

### Hide a window

A hidden window is on neither the screen nor the taskbar, and its page runs on: it hears contexts and
intents, and opens again at once.

```ts
import { windows } from '@qordia/platform';

const { instanceId } = await windows.current();
await windows.hide(instanceId);
// Once there is something to see.
await windows.show(instanceId);
```

`windows.show` brings the window back where it was, and leaves the keyboard where it is, but on macOS the
window may take it. A window that was minimised comes back minimised. `windows.focus` shows a hidden window too,
restores it and gives it the keyboard, as does picking the app in the dock. On a desk with no dock, only code
brings a hidden window back, so an app that hides its last one needs a reason to show it again, such as an
intent it listens for.

An app may hide its own windows, and with `windows.manage` those of other apps. An [agent](agents.md) may
neither hide a window nor show a hidden one.

- A window that is snapped to others or is a tab leaves them as it hides, and comes back as a window of its
  own. While the user is dragging a window, that fails with the code `conflict`.
- So does snapping, minimising, maximising or restoring a hidden window, and making it a tab.
- On Windows the page is not told that it is hidden: `document.visibilityState` stays `visible`, and its timers
  and animations go on at full speed, so stop what only draws. `window.stateChanged` says when `shown` changes.
  macOS may slow the page down, or pause it, as it does those of other windows out of sight.
- A layout does not keep that a window is hidden: the next time the desk opens, the window shows. An app that
  is to start out of sight hides its window as its page loads, and the user sees it for a moment.

## Who signed in

On a desk where [users sign in](manifest.md#sign-in), an app gets access tokens for the scopes its
manifest entry declares:

```ts
import { auth } from '@qordia/platform';

const token = await auth.getToken(['api://trading/trades.read']);
await fetch('https://trading.acme.example/trades', {
  headers: { authorization: `Bearer ${token}` },
});
await auth.onSignOut(() => saveDraft());
```

Ask for a token before each call. The runtime reuses and renews them.

## State

An app can keep any JSON on the desk, and hear when it changes:

```ts
import { state } from '@qordia/platform';

await state.set('zoom', 2);
// With the watchlist now, and each time it changes.
await state.subscribe('watchlist', showWatchlist, { scope: 'user' });
```

The `scope` says who shares a key:

| Scope | Who shares it | Needs `state.shared` |
|---|---|---|
| `app` (default) | This app, for this user | no |
| `user` | Every app of this user | yes |
| `team` | Everyone on the desk's state service. Read-only | yes |
| `machine` | Everyone who signs in to the desk with this computer account. It never leaves the computer | yes |

With a [server of your own](run-a-server.md), state in the `app` and `user` scopes follows the user
to their other computers. If two of them change a key while apart, the later change wins. To keep a
value on this computer, set it with `sensitive: true`.

An app has at most 64 keys of its own, and a value is at most 64 KiB of JSON.

## Workspaces

The desk saves its windows while it runs and when the user quits, and opens with them the next time.
An app can keep something for each of its windows:

```ts
import { app } from '@qordia/platform';

render(await app.getSavedState());
await app.onSaveState(() => ({ scroll: window.scrollY }));
```

An app with the `workspaces.manage` permission also saves the desk under a name, and brings it back:

```ts
import { workspaces } from '@qordia/platform';

await workspaces.save('Morning');
await workspaces.restore('Morning');
```

`save` replaces the user's workspace of that name. It fails with `conflict` while no window is open, as
there is nothing to save, and when windows do not finish opening or closing in time.

`list` gives the user's workspaces and the team's, `delete` removes one of the user's own, and
`setDefault` names the one the desk opens with when it has no last session, or none with `null`.
Users save, open and delete theirs in [the launcher](save-state.md#save-a-layout-under-a-name).

`restore` closes every window, and opens those of the workspace where they were, with their
channels, what those held, and their state. No other app opens until then: `windows.open` fails with
`conflict`.

With the `workspaces.publish` permission, an app gives the team a copy of one of the user's own
workspaces, for everyone who uses the desk or for those with one of its [roles](manifest.md#roles):

```ts
await workspaces.publish('Morning');
await workspaces.publish('Morning', { role: 'trader' });
await workspaces.unpublish('Morning', { role: 'trader' });
```

The copy has all that the workspace has: the windows, their channels, the contexts on those and the
state the apps kept. Others find it in their list within a minute, unless they have a workspace of
their own with that name, and publishing it again replaces it. The call settles once the desk's
[storage service](storage-server.md#team-layouts-by-role) has it, which refuses users without one of
the roles in `auth.roles.admins` with `permission_denied`. Without the network it fails with
`unavailable`, and is not tried again.

## Notifications

Any app may show the user a notification, of 64 KiB at most:

```ts
import { notifications } from '@qordia/platform';

await notifications.create({
  title: 'Order filled',
  body: '100 AAPL at 189.20',
  context: { type: 'fdc3.instrument', id: { ticker: 'AAPL' } },
  actions: [{ title: 'Open ticket', intent: 'StartTrade' }],
  metadata: { traceId: 'order-7' },
});
```

Each of its buttons, four at most, raises its FDC3 intent with the notification's `context`,
unless it has its own, and with `metadata` as the intent's `AppProvidableContextMetadata`. A
`context` needs a `type`. The desk's modules may add buttons for the context's type. The desk's
notification center shows it. On a desk without one, or if the center does not take it within ten
seconds, the operating system shows it without buttons, titled with the app's name: five in ten
seconds at most, and while the desk is locked only that the app sent one.

## The desk's look

A page in a window of the desk has every token of its theme as a CSS custom property, such as
`var(--q-color-surface)`, kept current as the look changes. For what CSS cannot reach, such as a
chart drawn on a canvas, `theme` gives the same tokens:

```ts
import { theme } from '@qordia/platform';

// With the look now, and each time it changes.
await theme.subscribe(({ variables }) => chart.redraw(variables['--q-color-accent']));
await theme.setMode('dark');
```

`mode` is what the desk shows: `light`, `dark`, or `high-contrast` whenever the system asks for it.
On macOS that is "Increase contrast", in the theme's own colours; the CSS media feature
`forced-colors` tells a page whether the system's colours replace them, as in Windows' contrast
themes.
`choice` is the mode the user picked, `system` to follow the system, else the team's, else the
desk's. `setMode` picks the user's, which follows them to their other computers, and rejects with
`permission_denied` when machine policy locks it, as `locked` says. `get` gives the look now,
`onChange` each new one, and `subscribe` both. A new look comes when the system turns dark, light
or high contrast, asks for less motion or changes its accent, the user picks another mode, or
another user signs in. With `reducedMotion`, every time in `tokens` is 0. `theme` names the theme
package (`id`, `name`, `productName`) and, when it has them, the addresses of its `logo` for the
look the desk shows, its dark one on a dark background, and of its sound for a new notification,
`notificationSound`, for a page to show and play. In React, `useTheme()` gives the look as it
is now.

## The desk's settings

With `settings.manage` in its [manifest permissions](manifest.md), a page lists every setting of the
desk and the key of each command, and gives the user's own, as a settings page does:

```ts
import { settings } from '@qordia/platform';

await settings.onChange(render); // Before listing, so no change is missed.
for (const setting of await settings.list()) render(setting);
await settings.set('acme.toasts.seconds', 12); // `null` takes the user's value back.
await settings.setShortcut('acme.audit.show', 'Alt+A'); // `null` takes the user's key back.
```

`list` gives the desk's own settings first, such as `qordia.desk.themeMode`, then each module's in
the desk's order. Each has its `id`, the `module` that declares it (`id` and `title`), its `name`,
its `declaration` from that module's manifest (`type`, `default`, `enum` and so on, enough to draw
a form for any module's settings), with its title and description and its module's title in the
user's locale, and for an `enum` the `labels` to show for its values, in their order, its `value`
for the user, where that comes from (`from`:
`default`, `desk`, `team` or `user`), and whether machine policy has `locked` it. `onChange` hears
of each setting whose value for the user changes or comes from elsewhere, here or, unless its
`scope` is `machine`, on another computer; when another user signs in, list the settings again. `set` rejects with
`not_found` for an id no module declares, `invalid_input` for a value its declaration does not
allow, and `permission_denied` when policy locks the setting, its `details.lockedBy` `policy`.

`shortcuts` gives each command as `command` (its `id`, `title`, `module` and `hotkey`, the key that
runs it for the user), where the key comes from (`module`, `desk`, `team` or `user`) and whether
policy locks it. The user's keys follow them to their other computers. `setShortcut` rejects with
`conflict` when another command has the key the command would have, naming that command in
`details.command`, and with `permission_denied` when policy locks the command's key. No event tells
of a key that changes: list the shortcuts again.

## Agents

An app that the desk's manifest makes an [agent](agents.md) lists and uses its tools with `agent`:

```ts
import { agent } from '@qordia/platform';

const tools = await agent.tools();
const { windows } = await agent.call('list_windows');
```

`call` waits while the desk [asks its user](agents.md#approvals) to approve what the tool does. Its
third argument takes a `traceId` for the call's audit record, and a `signal` that gives up on the call.

`gateway.fetch` is `fetch` for the [models and MCP servers](gateway.md) that the manifest lists for the
agent. The desk signs in there, so the page holds no key:

```ts
import { gateway } from '@qordia/platform';

const openai = new OpenAI({ apiKey: 'none', dangerouslyAllowBrowser: true, fetch: gateway.fetch });
```

`gateway.endpoints()` lists them, each with its URL. [Write an agent](write-an-agent.md) has the rest: a
template, and the tools in the shape that agent loops take.

## Errors

A call that fails rejects with a `QordiaError`. Act on its `code`: `permission_denied` when the
manifest does not grant the call, `unauthenticated` when the user must sign in (again), and
`unavailable` when the page is not in a Qordia window, or the sign-in provider cannot be reached.

## Where windows are

Positions and sizes are in logical pixels. The calls that change a window resolve once the window system
has been asked, and it may refuse. Events tell when something has happened: `app.launched`,
`app.closed`, and `window.moved`, `.resized`, `.focused`, `.blurred`, `.stateChanged` and `.arranged`.

## Testing

`desk.connect('chart')` in [`@qordia/testing`](fdc3.md#testing-apps-without-the-runtime) gives the
same API, run by the real runtime. If the manifest has `auth`, the user `alice` has signed in. The
desk's system asks for no dark mode, high contrast or less motion until
`desk.setSystemLook({ dark, highContrast, reducedMotion })` says what it asks for, and every page
hears of the look that follows. `createDesk(manifest, { locked })` has machine policy lock the
settings and keys it names as `LockedSettings` entries, by id or by prefix such as `qordia.dock.*`;
an entry that names neither fails the desk, where policy would lock every setting.
