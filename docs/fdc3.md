# FDC3 3.0 in Qordia

Qordia's desktop agent is a standard [FDC3 3.0](https://fdc3.finos.org/docs/3.0/api/spec)
desktop agent. FDC3 3.0 apps run unchanged, and so do 2.x apps that call nothing
[3.0 removed](#coming-from-fdc3-2x). Apps broadcast and listen on user, app and private channels,
open apps, and raise and handle intents. The apps a desk has, and the intents each handles, come
from its manifest (see [the desk manifest](manifest.md)).

## `window.fdc3` in every app window

The runtime puts `window.fdc3` in every app window before the app's own scripts run. Apps
install nothing. It is there at once. It joins the desktop agent once the page's DOM has
loaded, once its blocking, deferred and module scripts have run (see ADR 0003 for why), and
calls made before then wait for it. Then the window gets the standard `fdc3Ready` event. Code
written for any FDC3 desktop agent can wait for `window.fdc3` the standard way:

```js
const fdc3 =
  window.fdc3 ??
  (await new Promise((resolve) => {
    window.addEventListener('fdc3Ready', () => resolve(window.fdc3), { once: true });
  }));
```

When more than one app or window can handle a raised intent, the desk's intent resolver
[module](modules.md) asks the user. It lists a new window of each app whose manifest entry
declares the intent, and each open window listening for it, under the names in the manifest, with
each open window's number, user channel and whether it is in use. A raise with `newInstance: true`
lists only new windows, and one with `false` only open ones. Cancelling rejects the raise with
`UserCancelledResolution`, and so does a desk without a resolver, such as one with
`"modules": []`.

A [native app](native-apps.md#contexts-and-intents) gets contexts and intents too, over the bridge or as the
arguments that its program starts with.

An app opened with `fdc3.open` has 30 seconds to join the desktop agent, or the opener's call fails
with `ApiTimeout`. If it is opened with a context, it must also listen for that type by then, or the
call fails with `AppTimeout`.

`fdc3.close()` and `window.close()` both close the app's window.

The examples show it end to end: `pnpm dev` opens a blotter and a chart. Clicking a trade in
the blotter broadcasts its instrument on user channel 1, and the chart redraws. A trade's Chart
button raises `ViewChart`, which the chart and the price ladder both handle.

## Who sent a context

Every context and intent handler gets the context's metadata as its second argument:

```js
await fdc3.addContextListener('fdc3.instrument', (instrument, { source, timestamp, traceId }) => {
  console.log(`${source.appId} sent ${instrument.id.ticker} at ${timestamp.toLocaleTimeString()}`);
});
```

Qordia sets `source` and `timestamp` itself, so an app cannot pretend to be another. The sender may
add a `traceId`, `signature`, `antiReplay` and `custom` data, as the last argument of `broadcast`,
`open`, `raiseIntent` and `raiseIntentForContext`. Qordia passes them on unchanged, and does not
check signatures. A context and what its sender adds may be 1 MiB together.

## The channel of a window

On Windows an app's window shows its user channel before its title: a dot in the channel's colour, with
its number in it. Off a channel, the desk's icon is there, which the taskbar and Alt+Tab keep. The menu
that opens from the dot, by a right click on the title bar or with Alt+Space has a menu **Channel** to
change it.

A window can show it in two more ways, which are off unless the desk turns them on in
[its manifest](manifest.md#theme), or the user in the settings:

| In `theme.channels` | The user's setting | What it shows | Default |
|---|---|---|---|
| `icon` | `qordia.desk.channelIcon` | The dot before the title, on Windows | `true` |
| `name` | `qordia.desk.channelName` | The channel's name after the title, such as "Chart (Channel 2)" | `false` |
| `border` | `qordia.desk.channelBorder` | The channel's colour on the window's border, on Windows 11, except with a contrast theme on | `false` |

A change applies to open windows at once. The [team file](manifest.md#team-defaults) can set them too, and
[machine policy](policy.md#locked-settings) can lock them. While a window says that
[an agent changed it](agents.md#see-and-stop-an-agent), its title and border leave the channel out.

On macOS, windows have neither the dot nor the menu. Turn on `showChannels` of
[the dock](modules.md#qordias-own-modules) there, so that users see and change channels in it. `name` puts
them in the titles.

An app that uses no channels leaves all of this out with `window.showChannel` in
[its entry](manifest.md#apps). Its window can still be put on one from a dock that shows channels.

## Recipes

**Share a selection with the apps on the user's channel.** The user puts windows on a channel, from
[the window itself](#the-channel-of-a-window) or a dock that shows them. An app broadcasts and listens without
naming one:

```js
await fdc3.broadcast({ type: 'fdc3.instrument', id: { ticker: 'AAPL' } });
await fdc3.addContextListener('fdc3.instrument', (instrument) => showQuote(instrument.id.ticker));
```

**Open another app on a context.** Raise an intent: the app that handles it opens, or one already
open gets it. That app names the intent in its entry's
[`interop.intents.listensFor`](manifest.md#apps) and listens for it:

```js
// The blotter
await fdc3.raiseIntent('ViewChart', { type: 'fdc3.instrument', id: { ticker: 'AAPL' } });

// The chart
await fdc3.addIntentListener('ViewChart', (instrument) => drawChart(instrument.id.ticker));
```

**Get an answer back.** An intent's handler may return a context, which the app that raised it
reads from the resolution:

```js
// The pricer
await fdc3.addIntentListener('GetPrice', (instrument) => ({
  type: 'fdc3.valuation',
  value: price(instrument.id.ticker),
  CURRENCY_ISOCODE: 'USD',
}));

// The app that asks
const resolution = await fdc3.raiseIntent('GetPrice', instrument);
const valuation = await resolution.getResult();
```

**Talk between apps on a channel of their own.** An app channel joins the apps that name it,
whatever user channel each is on:

```js
const orders = await fdc3.getOrCreateChannel('acme.orders');
await orders.addContextListener('fdc3.order', (order) => addRow(order));
await orders.broadcast(order);
```

## Coming from FDC3 2.x

These calls are gone:

| Removed | Use |
|---|---|
| `getSystemChannels()`, `joinChannel(id)` | `getUserChannels()`, `joinUserChannel(id)` |
| `addContextListener(handler)` | `addContextListener(null, handler)` |
| `open('Chart')`, and an app's name as the target of a raised intent | `open({ appId: 'chart' })` |
| `onAddContextListener`, `onUnsubscribe` and `onDisconnect` on private channels | `addEventListener('addContextListener', handler)`, and so on |
| `import { broadcast } from '@finos/fdc3'`, and the like | `fdc3.broadcast` |

These behave differently:

- An app may listen only once for an intent, unless each listener names its own context types with
  `addIntentListenerWithContext`. Another listener fails with `IntentListenerConflict`.
- `open` fails for an app that never joins the desktop agent, even without a context.

These are new:

- `channel.clearContext(type)` forgets the channel's context of that type, or of every type. Apps
  hear of it with `channel.addEventListener('contextCleared', handler)`.
- `addContextListener` takes a list of up to 32 context types.
- `raiseIntent` and `raiseIntentForContext` take `newInstance`: `true` for a new window, `false` for
  one already open.
- `channel.getCurrentContextWithMetadata()` and `resolution.getResultMetadata()`.

## Testing apps without the runtime

`@qordia/testing` runs apps against the real runtime, compiled to WebAssembly, in Vitest, Jest or a
browser test runner. Nothing needs the desktop shell or Rust.

```ts
import { createDesk } from '@qordia/testing';

const desk = await createDesk(manifest, {
  onLaunch: async (appId, { fdc3 }) => {
    await fdc3.addIntentListener('ViewChart', showChart);
  },
  chooseIntent: ([options]) => Promise.resolve({ intent: 'ViewChart', appId: options.apps[0] }),
});
const { fdc3 } = await desk.connect('blotter');
await fdc3.raiseIntent('ViewChart', { type: 'fdc3.instrument', id: { ticker: 'AAPL' } });
```

- `createDesk(manifest, options)` takes the desk manifest (`qordia.json`).
- `desk.connect(appId)` opens a window of that app and returns what its page gets: `fdc3`,
  already connected, and the [platform API](platform.md). An app of `type` `other`, and a
  [native app that speaks FDC3](native-apps.md#a-program-that-speaks-fdc3), joins as its
  program would. If it is an agent, `approve` first says whether to let it in. A test desk starts no native
  app: call `desk.connect` for it before you raise an intent at it.
- `install()` on it makes the test's page that app's page, so components under test find
  `window.fdc3` and `@qordia/platform`.
- `onLaunch(appId, app)` is called for each instance the agent starts itself, such as for
  `fdc3.open` or a raised intent, so the test can add the listeners the real app would.
- `fdc3.close()` closes the app's window, but the test's page stays, so do not wait for the call: as
  FDC3 says, nothing answers it.
- `chooseIntent(appIntents, context)` picks the app or instance when the agent leaves the
  choice to the user, as the desk's intent resolver does. It returns the `{ intent, appId }` to
  raise at, or nothing when the user cancels. Without it the resolver in `modules` asks, and on a
  desk without one a raise that needs the user rejects with `UserCancelledResolution`.
- `approve(approval)` answers as the user would when an [agent](agents.md#approvals) wants to change
  something: `'deny'`, `'allowOnce'` or `'allowUntilSignOut'`. `approval` has what the desk's window
  says. Without it nobody is there to approve anything, so the desk refuses it.
- `endpoints(request)` answers what agents send through [`gateway.fetch`](gateway.md#test-it), as the
  models and MCP servers of the manifest would. Without it none can be reached. `scriptedModel(turns)`
  [answers as a model](write-an-agent.md#test-it) that says what you write.
- `modules` runs [modules](modules.md#testing) on the desk, each from its manifest and its
  definition.
- `desk.systemNotifications` lists the `{ title, body }` of each
  [notification](platform.md#notifications) the operating system showed, as the shell would: on a
  desk without a notification center, or once one has waited ten seconds for the center.

## A desktop agent over another transport

`@qordia/sdk-fdc3` builds the `DesktopAgent` an app sees. It is the FINOS reference proxy over
the FDC3 Desktop Agent Communication Protocol, so any transport that carries those messages
can reach the desktop agent.

- `new QordiaMessaging(identity, send)` carries the protocol for the app instance `identity`.
  It hands each message to `send` as JSON, in the order the app made its calls, and takes the
  agent's messages through `receive(message)`.
- `createDesktopAgent(messaging, chooseIntent, approvalWaitMs)` returns the `DesktopAgent`. Call
  `connect()` on it before use. `chooseIntent` is asked when the user must pick the app for an intent.
  `approvalWaitMs` is how much longer requests may wait, for the user to approve them: the desk gives
  it to its [agents](agents.md#approvals) in the metadata of their instance, and it is 0 for others.

## The runtime's IPC

`@qordia/protocol` is the only package that talks to the runtime's IPC. The runtime's preload
gives each app page its `connection`, so apps bundle no Tauri code (see ADR 0004). Use
[`@qordia/platform`](platform.md) over it.

`@tauri-apps/api` is pinned to the minor version of the `tauri` crate the runtime is built
with. Upgrade the two together.
