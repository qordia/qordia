# Move your apps to Qordia

Your team has web apps in another desktop container, and maybe a shell of your own that arranges them. On a
Qordia desk they stay the web apps they are. What changes is the code that calls the container. This page
names Qordia's way for each job that such code does, and says **not yet** where there is none.

- **The pages, their builds and their addresses stay.** The desk opens the same URLs, and a team releases
  its app as before.
- **Calls to the container change**, to [`window.fdc3`](fdc3.md), an open standard, and to
  [`@qordia/platform`](platform.md). Qordia copies no other container's API, so code for one does not run
  here as it is.
- **The shell goes.** The desk is the shell, with a dock, a launcher, tabs, saved layouts and notifications.
  What yours was set up with goes in [`qordia.json`](#from-a-shells-configuration-to-qordiajson).

## What your apps do today

| The job | On a Qordia desk |
|---|---|
| Tell other apps what the user picked, and hear it | [`fdc3.broadcast` and `fdc3.addContextListener`](#contexts-and-intents) |
| Ask another app to do something, and get its answer | [`fdc3.raiseIntent`, and the resolution's `getResult`](#contexts-and-intents) |
| Let the user pick which app does it | The desk asks them, with [its intent resolver or yours](modules.md#resolving-intents) |
| Send messages that are not FDC3 contexts | [App and private channels, or shared state](#messages-of-your-own) |
| Open another app | [`windows.open(appId)`](#windows-and-views), or `fdc3.open` with a context |
| Open one view of an app | [`windows.open(appId, { route })`](#windows-and-views) |
| Give a window the title of its page | [`"window": { "title": "page" }`](#windows-and-views) |
| Move, size, minimise, maximise, restore or close a window | [`windows.move`, `resize`, `minimize`, `maximize`, `restore`, `close`](#windows-and-views) |
| Hide a window and show it again, while its page runs on | [`windows.hide`, `windows.show`](platform.md#hide-a-window) |
| Bring a window to the front | [`windows.focus`](#windows-and-views), which shows a hidden one too |
| Snap windows together, and make tabs of them | On Windows, [`windows.snap`, `windows.tab`](windows.md#in-an-app), and the user with the mouse or the keyboard |
| Hear what happens to a window | [`events.on`, `windows.onEvent`](#windows-and-views) |
| Save and open layouts | [`workspaces`](#layouts-and-state), and the desk by itself |
| Keep what a window shows, in the layout | [`app.onSaveState`](#layouts-and-state) |
| Keep what the user set, in the app | [`state`](#layouts-and-state) |
| Sign the user in, and get tokens | [`auth.getToken`](#sign-in) |
| Show a notification, and hear of its buttons | [`notifications.create`](#notifications) |
| Change a notification, or take it back | **Not yet** |
| Keys of one app | [The page's own `keydown`](#keys) |
| Keys that work in every window of the desk | [A module's command](#keys) |
| Start a program on the computer | [A native app](#programs), which the user or an app opens |
| Save a file | [The page's own download](#files), which the window shows in a list |
| Find out whether the app runs in a container | [`fdc3.getInfo`](#which-desk-the-app-is-on) |
| Open a window with `window.open`, or a link with `target="_blank"` | **Not yet**: nothing opens. For a view of the app, use `windows.open` with a `route` |
| Open a web page in the user's browser | **Not yet** |
| Ask the user before a window with unsaved work closes | **Not yet**. [Keep the draft](#layouts-and-state) instead |

If your app does something that is not here, [open an issue](https://github.com/qordia/qordia/issues/new)
and say what it is for.

## Contexts and intents

An app that already uses FDC3 changes little: `window.fdc3` is there before its scripts run. [Coming from
FDC3 2.x](fdc3.md#coming-from-fdc3-2x) lists the calls that FDC3 3.0 removed, with what to call in their
place.

```js
// Tell the apps on this window's channel what the user picked, and hear what they pick.
await fdc3.broadcast({ type: 'fdc3.instrument', id: { ticker: 'AAPL' } });
await fdc3.addContextListener('fdc3.instrument', ({ id }) => showOrdersOf(id.ticker));

// Ask whichever app the user picks to do something, and get its answer.
const resolution = await fdc3.raiseIntent('GetPrice', { type: 'fdc3.instrument', id: { ticker: 'AAPL' } });
const price = await resolution.getResult();
```

The app that handles an intent names it in [its manifest entry](manifest.md#apps), so the desk can open it.

## Messages of your own

A name for a topic, on which apps send each other anything, is an FDC3 app channel. What goes on it is a
context, which is any JSON with a `type`, so give yours a name of your own:

```js
const topic = await fdc3.getOrCreateChannel('acme.orders');
await topic.addContextListener('acme.order-changed', ({ order }) => refresh(order));
await topic.broadcast({ type: 'acme.order-changed', order: 5 });
```

A request with one answer is an intent, as above, and a conversation of two windows is a [private
channel](https://fdc3.finos.org/docs/3.0/api/ref/PrivateChannel). A value that apps share, and that is still
there tomorrow, is [shared state](platform.md#state):

```js
import { state } from '@qordia/platform';

await state.set('watchlist', ['AAPL', 'MSFT'], { scope: 'user' });
await state.subscribe('watchlist', showWatchlist, { scope: 'user' });
```

## Windows and views

```js
import { events, windows } from '@qordia/platform';

// Another app, and one view of this one as a tab beside it.
const chart = await windows.open('chart', { size: { width: 640, height: 420 } });
await windows.open('orders', { route: '/orders/today', tabWith: chart.instanceId });

await windows.move(chart.instanceId, { x: 40, y: 40 });
await windows.maximize(chart.instanceId);
await windows.restore(chart.instanceId);
await windows.focus(chart.instanceId);

// What happens to this window, and to any window that this app controls.
const me = await windows.current();
await windows.onEvent(me.instanceId, ({ type }) => console.log(type));
await events.on('app.closed', ({ window }) => console.log(`${window.title} closed`));
```

An app needs the permission `apps.launch` to open windows, and `windows.manage` to control those of other
apps. Both are in its manifest entry, not in its code.

If your app has a window for each of its views, give each [a route](platform.md#open-an-app-at-a-route) and
let the window's title follow the page's, with `"window": { "title": "page" }` in the entry, so that three
tabs of one app have three names. `examples/orders-desk.json` in Qordia's repository is a desk that does
this. Where a view is better off as an app of its own, with its own place in the dock and the launcher, give
it a manifest entry of its own. Two entries with the same [`session`](data-protection.md#apps-are-apart)
share their cookies and storage.

## Layouts and state

The desk saves its windows, tabs, groups and channels by itself, and opens with them the next time. An app
adds what its window shows:

```js
import { app, workspaces } from '@qordia/platform';

const saved = await app.getSavedState();
if (saved !== null) fillIn(saved.draft);
await app.onSaveState(() => ({ draft: currentDraft() }));

// With the permission `workspaces.manage`, from a button of yours. The launcher has the same for its users.
await workspaces.save('Morning');
await workspaces.restore('Morning');
```

[Save layouts and state](save-state.md) has the rest: what the user set in an app, and a server that takes
it all to their other computers. The layouts that your shell saved do not come along. Arrange the windows
once on the new desk and [publish that workspace](platform.md#workspaces) to the team.

## Sign in

The desk signs the user in once, and each app asks it for tokens. No page holds a refresh token:

```js
import { auth } from '@qordia/platform';

const token = await auth.getToken(['api://orders/orders.read']);
```

An app that signs its users in by itself, with a redirect in its own page, may go on doing so.

## Notifications

A button on a notification raises an intent. To hear of it in the window that made the notification, aim the
intent there:

```js
import { notifications, windows } from '@qordia/platform';

const { appId, instanceId } = await windows.current();
await fdc3.addIntentListener('AcknowledgeOrder', ({ id }) => acknowledge(id.order));

await notifications.create({
  title: 'Order filled',
  body: '100 AAPL at 189.20',
  context: { type: 'acme.order', id: { order: '5' } },
  actions: [{ title: 'Got it', intent: 'AcknowledgeOrder', app: { appId, instanceId } }],
});
```

Without `app`, any app that handles the intent may take it, and it opens if it does not run.

## Keys

Keys that work while the app's window has the keyboard are the page's:

```js
addEventListener('keydown', (event) => {
  if (event.ctrlKey && event.key === 'k') openSearch();
});
```

A key that works in every window of the desk belongs to a command of a
[module](modules.md#commands-and-dock-items), and the user can change it. No key works while another program
has the keyboard.

## Programs

A program that is already on the computer, such as Excel or an in-house tool, goes in `apps` as a
[native app](native-apps.md). The user opens it from the dock like any other, and an app does so with
`windows.open(appId)`:

```json
{ "appId": "risk", "title": "Risk Monitor", "type": "native",
  "details": { "path": "%ProgramFiles%\\Acme\\Risk\\Risk.exe", "arguments": "/desk london" } }
```

Only the manifest names a program and its arguments. To have the program show something, an app raises an
intent, and the manifest says which values of the context
[become arguments](native-apps.md#a-context-as-arguments). A program that
[speaks FDC3](native-apps.md#a-program-that-speaks-fdc3) gets contexts as it runs. The desk
does not have the program's windows, so layouts do not keep them yet.

A program that you write to work with the desk can be an [extension](manifest.md#extensions). The desk starts
and stops it, and it listens for an intent, so that any app can ask it:

```js
// In a Node.js extension, which `npx qordia add extension opener --node` writes.
await fdc3.addIntentListener('OpenReport', ({ id }) => startReport(id.file));
```

The desk knows an extension from its folder or an installed npm package, so a desk that opens from a URL has
none.

## Files

A page saves a file as in any browser, with a link that has `download` or a script that clicks one. The
window shows the file in the browser's own list of downloads:

```html
<a href="/orders.csv" download>Save the orders</a>
```

[`protection`](data-protection.md#what-leaves-a-window) in the app's manifest entry can block that, and
printing.

## From a shell's configuration to `qordia.json`

| What your shell is told | In `qordia.json` |
|---|---|
| Its name and icon | `platform.name`, `platform.icon` |
| The address and the title of each window or view | An entry in `apps`: `details.url` and `title` |
| The size of a window, and whether it can change | The entry's `window` |
| What a window may do with the others | The entry's `permissions` |
| Which windows open at the start | `workspaces`, and `platform.startWorkspace` |
| Where they are, and what is a tab of what | A workspace that you save on the desk and publish, named in `state.defaults.workspace` |
| Colours, fonts and the look of title bars | `theme` |
| Who may sign in, and where | `auth`, and `roles` for apps that only some users get |
| Programs to start | `apps`, with `"type": "native"` |
| Services of your own that run with it | `extensions` |
| Keys for all of its windows, and items in the tray's menu | `modules` |
| The version of the container | `runtime.version` |
| Scripts to run in every page | Nothing. A page imports what it needs |

A shell that opened an order view and two charts becomes this:

```json
{
  "$schema": "https://qordia.app/schemas/platform-manifest.v1.json",
  "platform": { "id": "acme-orders", "name": "Acme Orders", "startWorkspace": "day" },
  "apps": [
    { "appId": "orders", "title": "Orders", "type": "web",
      "details": { "url": "https://orders.acme.example/" },
      "permissions": ["apps.launch"],
      "window": { "width": 900, "height": 600, "title": "page" } },
    { "appId": "chart", "title": "Chart", "type": "web",
      "details": { "url": "https://charts.acme.example/" } }
  ],
  "workspaces": [
    { "id": "day", "title": "Day",
      "apps": [{ "appId": "orders" }, { "appId": "chart" }, { "appId": "chart" }] }
  ]
}
```

`npx create-qordia` makes a desk to start from, and `npx qordia validate` says what is wrong in one, and how
to fix it.

## Run both desks while you move

Both can run on one computer at the same time, and one build of an app can serve both. They know nothing of
each other: a user signs in to each, and what an app broadcasts on one is not heard on the other. So move
the apps that talk to each other together.

1. **Find the calls.** Search the apps for the container's global object and for its packages. The files and
   lines are the work there is.
2. **Put them behind one file of yours**, while the apps still run only where they do today. The rest of the
   app calls that file.
3. **Write `qordia.json`** with the apps' addresses as they are, and open it with `npx qordia dev`. What
   needs no container works at once.
4. **Add Qordia to that file**, a job at a time, from the table above.
5. **Move the users**, a team at a time. Then delete the old half of the file.

### Which desk the app is on

An app that asks the old container's global object whether it runs there hears no on a Qordia desk. If it then
does what it does in a plain browser, it calls `window.open`, which opens nothing here, or shows no
notifications. So there are three answers, not two, and the file asks the desktop agent for the new one:

```js
// desk.js: the only file that knows which desk the app is on.
import { windows } from '@qordia/platform';
import { isThere, openOrderThere } from './other-desk.js';

const info = await window.fdc3?.getInfo();
const isQordia = info?.provider === 'Qordia';

export function openOrder(id) {
  if (isQordia) return windows.open('orders', { route: `/orders/${id}` });
  if (isThere) return openOrderThere(id);
  // A plain browser.
  return window.open(`/orders/${id}`);
}
```

Ask `isQordia` first, and ask for the old container's global object with `typeof` or as a property of `window`:
its bare name is an error where it does not exist. In a browser, with no desk, `window.fdc3` is not there, and
calls of `@qordia/platform` reject with the code `unavailable`.

[Test the app](fdc3.md#testing-apps-without-the-runtime) on a desk in Vitest, with no desk installed, before
anyone moves.
