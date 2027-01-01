# Node.js programs

`@qordia/node` lets a Node.js program, such as a pricing service or a script, take part in a
running desk. The program broadcasts and listens on channels, and raises and handles intents,
with the same standard FDC3 3.0 API that `window.fdc3` gives a window. It also reads and writes the
desk's state and asks for the user's tokens. It needs Node.js 22 or later and nothing else: no
compiler, and no runtime of its own.

```sh
npm i @qordia/node
```

```js
import { connect } from '@qordia/node';

const desk = await connect({ appId: 'prices' });

await desk.fdc3.addIntentListener('GetPrice', async (instrument) => ({
  type: 'qordia.price',
  id: instrument.id,
  value: await priceOf(instrument.id.ticker),
}));
await desk.fdc3.joinUserChannel('fdc3.channel.1');
await desk.fdc3.broadcast({ type: 'fdc3.instrument', id: { ticker: 'MSFT' } });
```

The program joins as one of the desk's apps of `type` `"other"`, which the desk's manifest lists:

```json
{
  "appId": "prices",
  "title": "Prices",
  "type": "other",
  "interop": { "intents": { "listensFor": { "GetPrice": { "contexts": ["fdc3.instrument"] } } } },
  "permissions": ["state.shared"]
}
```

It gets only the `permissions` its entry lists, and the user's roles decide whether it may join,
as they decide whether a window of the app may open. The desk shows no window for it, and does not
start it: start the program yourself, before or after the desk, or list it as a [native
app](#a-program-that-the-desk-starts), which the desk starts.

## Connecting

`connect(options)` finds the running desk that has the app and joins it. It looks in the folder
where each running desk writes its bridge file (see [Finding the desk](bridge.md#finding-the-desk)),
and keeps looking until a desk with the app runs, for `timeout` milliseconds.

| Option | What it does |
|---|---|
| `appId` | The app that the program is, of `type` `"other"` or a native one. A program that [only the desk starts](#a-program-that-the-desk-starts) may leave it out. |
| `desk` | The desk's id, when more than one running desk has the app. |
| `timeout` | How long to look for the desk, in ms. 30 000 by default. |
| `reconnect` | Whether to join the desk again after the connection drops. `true` by default. |

It rejects with a `QordiaError`, the error that the platform SDK throws in a window, and the
program may check its `code`:

| `code` | Why |
|---|---|
| `unavailable` | No desk with the app ran within `timeout`. |
| `unauthenticated` | The desk does not know the program's secret, or, on a desk with sign-in, nobody is signed in. |
| `permission_denied` | The user's roles leave the app out, or the user did not let the [agent](#an-agent) in. |
| `limit_exceeded` | The desk has as many programs as it takes. |
| `invalid_input` | More than one running desk has the app, and `desk` does not say which. |

## What the program gets

`connect` resolves to the program's place on the desk:

| Property | What it is |
|---|---|
| `fdc3` | Standard FDC3 3.0, the same `DesktopAgent` as `window.fdc3` in the desk's windows. |
| `state` | `get`, `set`, `delete` and `subscribe`, as in the [platform SDK](platform.md). |
| `auth` | `getToken(scopes)`, `getUser()`, `onSignOut(handler)` and `onSessionChange(handler)`, as in the platform SDK. |
| `agent` | `tools()` and `call(tool, input)`, for an app that the desk's manifest makes an [agent](agents.md). The desk asks its user to approve what changes something, so its calls, and those of `fdc3`, may take a minute more. |
| `gateway` | `fetch`, for the agent's [models and MCP servers](gateway.md), and `endpoints()`, which lists them. The desk signs in there. |
| `onConnectionChange(handler)` | Calls `handler` with `'reconnecting'`, `'connected'` or `'closed'` as the connection drops, comes back or ends. |
| `close()` | Leaves the desk. The program exits once nothing else keeps it running. |

When the desk asks the user which app should handle an intent, the program's running copy is one
of the choices, beside the desk's windows.

## An agent

`npx qordia add agent <name> --template node` [writes one](write-an-agent.md).

The desk asks its user to [let an agent in](agents.md#let-an-agent-in), so for an app that is one,
`connect` waits up to a minute more for them, and rejects with `permission_denied` if they do not. They
are asked again when the agent joins again after a drop, unless they allowed it until they sign out. If
they do not let it in then, or stop it, its connection closes for good.

A program that acts only when its own user or a model says so, such as an MCP server, joins with
`connectAgent` instead. That asks nobody until the program first uses a tool, the gateway or FDC3:

```js
import { connectAgent } from '@qordia/node';

const desk = await connectAgent({ appId: 'assistant' });
const tools = await desk.agent.tools();

const { apps } = await desk.agent.call('find_apps'); // Now the user is asked.
const fdc3 = await desk.fdc3();
```

It takes the options of `connect` except `reconnect`, as its place on the desk ends with its connection:
join again when the agent is next used. It resolves to `agent`, `gateway`, `fdc3()`,
`onConnectionChange` and `close`. An app that is no agent is refused with `permission_denied`.

## When the desk goes away

The connection drops when the desk quits, crashes or restarts, and when the user signs out. The
program then tries to join again, after half a second, then after twice as long each time, up to
30 seconds between tries, for as long as it runs. Each time it reads the bridge file again, since a
desk that starts again listens at a new port with new secrets.

While it is away, FDC3 calls wait for the desk and time out as they would in a window: a call that
waits for more than 10 seconds is dropped. The platform calls, `state`, `auth` and `agent`, reject at
once with `unavailable`.

Once it is back, the program is a new instance of its app, with a new `instanceId`, unless it is a [native
app](#a-program-that-the-desk-starts) and the desk never ended. It is on its
user channel and app channels again, and each of its listeners, for contexts, intents, events, the
state it follows and the session, listens again: the handles the program holds still unsubscribe.
Each listener hears its channel's context once, a native app's listeners for `userChannelChanged` hear the
channel it is on, and each state subscription hears the value its key
has now, which may have changed while the program was away. Events that happened while it was
away, such as a sign-out, are not replayed.
A private channel ends with the connection, and the other side hears that the program
disconnected.

Once the connection has closed for good, whatever still waits for the desk rejects with the reason, and
so does each later call. Pass `reconnect: false` to have the program end with the connection instead.

## A program that the desk starts

A program that the desk starts connects with `connect()` and no `appId`: environment variables from the desk
say which app it is.

**A [native app](native-apps.md#a-program-that-speaks-fdc3)** with `"native": { "fdc3": true }` joins as the
instance that the desk started:

```js
const desk = await connect();
await desk.fdc3.addIntentListener('ViewQuote', async (instrument, { source }) => {
  show(instrument.id.ticker, source.appId);
  return quoteOf(instrument.id.ticker);
});
```

Add the listener within 30 seconds of the start, or the raise that started the program fails. After a drop it
joins again as the same instance, on the user channel that the desk has it on now. Once that desk has ended, it
joins the next one that has its app, as another instance. If [another process takes its
place](native-apps.md#a-program-that-speaks-fdc3), its connection closes for good.

If the user may start the program without the desk too, give `connect` the `appId`: it then joins either way.

**An extension** is a program that the desk also stops. If its connection drops, it does not join again:
`onConnectionChange` reports `'closed'`, and the program should then exit, since the desk starts it
again.

## Testing a program

In Vitest, with no desk open, [`@qordia/testing`](fdc3.md#testing-apps-without-the-runtime) joins an app
of `type` `other`, or a native one that speaks FDC3, as its program would.

To test a program against a desk in continuous integration, where nobody is at the screen, run the
desk with [`--headless`](bridge.md#a-desk-without-windows): its programs and extensions join it
as they would any desk, and it opens no window.

## Other languages

Programs in other languages join over the same WebSocket. [Programs outside the desk](bridge.md)
describes the messages.
