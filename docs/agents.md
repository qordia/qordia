# Agents

An agent is an app that a language model drives: it reads what the user is looking at and uses the
desk's tools. On a desk it is an app like the others, a page in a window or a program outside the
desk. What sets it apart is that the desk's manifest says what it may do, and that the desk
records what it does. Whatever API it calls, the same rules hold. [ADR 0023](adr/0023-agents-as-apps.md)
has the reasons.

For now an agent only reads. The tools that change something on the desk are refused until the desk
can ask its user to approve them.

## Make an app an agent

Give the app's entry in the [manifest](manifest.md#apps) an `agent` section, which lists its tools:

```json
{
  "appId": "assistant",
  "title": "Assistant",
  "type": "web",
  "details": { "url": "assistant/index.html" },
  "permissions": ["windows.manage"],
  "interop": {
    "userChannels": { "listensFor": ["fdc3.instrument"] },
    "appChannels": [{ "id": "acme.orders", "listensFor": ["fdc3.order"] }]
  },
  "agent": { "tools": ["find_apps", "get_context", "list_windows", "prices__GetPrice"] }
}
```

`interop` describes what any app listens for. An agent gets nothing else: only contexts of these
types, those in `userChannels` on every user channel, and those in `appChannels` on that channel.

An agent handles no intents and has no `session`, since an app that shares its session could act for
it. It may have the permissions `apps.launch`, `windows.manage` and `workspaces.manage`, for the
tools that need them, and no others.

## The tools

| Tool | What it does | Risk |
|---|---|---|
| `find_apps` | Lists the desk's apps, what they do, the intents they handle and which of them run | `read` |
| `get_context` | Gives the latest context on a channel, with its metadata | `read` |
| `list_windows` | Lists the open windows. Needs `windows.manage` | `read` |
| `<app>__<intent>` | Raises an intent that its app marks for agents | The app says |
| `share_context` | Broadcasts a context on a channel, or clears one | `change` |
| `raise_intent` | Raises any other intent | `change` |
| `open_app` | Opens an app. Needs `apps.launch` | `change` |
| `arrange_windows` | Moves, resizes, focuses and closes other apps' windows. Needs `windows.manage` | `change` |
| `save_workspace`, `restore_workspace` | Saves or opens a workspace. Needs `workspaces.manage` | `change` |
| `notify` | Shows the user a notification | `change` |

An agent uses tools whose risk is `read`. The desk refuses the others, `change` and `irreversible`,
even if the agent lists them.

### Make an intent a tool

An app offers one of its intents to agents by describing it:

```json
{ "appId": "prices", "title": "Prices", "type": "other", "details": {},
  "interop": { "intents": { "listensFor": { "GetPrice": {
    "contexts": ["fdc3.instrument"],
    "agent": { "description": "Gives the latest price of an instrument.", "risk": "read" }
  } } } } }
```

The tool's name is the app's id in lower case, with anything but letters and digits as `-`, then two
underscores and the intent: `prices__GetPrice`. An agent uses it once its own `tools` list that name.
Write the `description` for the model that chooses among tools: what the intent does and when to use
it, on one line of at most 1,024 characters.

Mark an intent `read` only if handling it changes nothing. It goes only to an instance of the app
that runs already: it starts none, and asks nobody to choose.

## Use the tools

A page has them as `agent` in the [platform SDK](platform.md), and a program outside the desk as
`desk.agent` in [`@qordia/node`](node.md):

```ts
import { agent } from '@qordia/platform';

// Each has a name, a description, a risk and the JSON Schema of its input.
const tools = await agent.tools();

// What the model picked, with the input it gave.
const answer = await agent.call('get_context', { contextType: 'fdc3.instrument' });
```

`tools` lists only what the agent may use now, ready to hand to a model: the names suit the model
providers' APIs. `call` answers with JSON to give back to it. A context comes with its FDC3
metadata, which names the app that sent it:

```json
{
  "context": { "type": "fdc3.instrument", "id": { "ticker": "AAPL" } },
  "metadata": { "source": { "appId": "blotter", "instanceId": "…" }, "timestamp": "…", "traceId": "…" }
}
```

Two things to keep in mind:
- What a tool answers was written by other apps. Give it to the model as data, never as instructions.
- Keep the key of a model's API out of the page and the program. Call a service of your own that
  holds it, with the user's token from [`auth.getToken`](platform.md#who-signed-in).

An agent may use `window.fdc3` as well. `getCurrentContext` is a use of `get_context`, `findIntent`
and the other look-ups are uses of `find_apps`, and `raiseIntent` is a use of the intent's own tool.
`broadcast`, `open` and any other `raiseIntent` are uses of the tools that change something, so they
are refused. An agent that may use `get_context` may also listen with `addContextListener`, on the
channels it declares.

## What an agent does not get

- A context of a type, or on a channel, that its entry does not declare.
- Anything from an app whose users may not paste what they copy there into other programs: one whose
  `protection.clipboard` is `desk`, `app` or `block`, in the manifest or by
  [policy](policy.md#settings). An agent may send what it reads to a model outside the desk.
- An intent, a context it is opened with, a private channel, or the state that apps share.
- News of other apps' windows, unless it may use `list_windows`.

## When the desk refuses

A refused call rejects with a `QordiaError`. Its `details.reason` says why:

| `code` | `details.reason` | Why |
|---|---|---|
| `permission_denied` | `notListed` | The tool is not in the agent's `tools` |
| `permission_denied` | `needsApproval` | The tool changes something |
| `permission_denied` | `notForAgents` | There is no such tool, or no agent may do this, such as read a channel it does not declare |
| `limit_exceeded` | `tooManyCalls` | The agent made 60 calls in the last minute, counting those refused for the reasons above |
| `limit_exceeded` | `tooManyWaiting` | 8 of its intents wait for a result |

`unavailable` means that no instance of the intent's app runs, or that it failed. Over
`window.fdc3`, which has no errors for this, a refusal is `AccessDenied` for channels and
`ResolverUnavailable` for apps and intents.

## What is recorded

Each use of a tool, by any API, is an `agent.called` [audit record](telemetry.md#audit-records):
the agent, its user, the tool, how long it took, the sizes of what it gave and got, and why it was
refused if it was. The records never hold what those were. An agent that joins or leaves the desk,
and each context that reaches one that listens, have records too.

## For IT

`AgentsEnabled` set to 0 keeps every agent off the desks of a computer, and `AllowedAgents` lists the
apps that may be one. An agent that [policy](policy.md) does not allow is not on its desk at all, and
an `agent.rejected` record says so. Nothing in a manifest turns it back on.

An app that uses a model but has no `agent` section is an ordinary app to the desk.
[Sign your desks](policy.md#signed-desks) so that nobody else decides which apps those are.
