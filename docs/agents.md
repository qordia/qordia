# AI agents on the desk

An agent is an app that a language model drives: it reads what the user is looking at and uses the
desk's tools. On a desk it is an app like the others, a page in a window or a program outside the
desk. What sets it apart is that the desk's manifest says what it may do, and that the desk
records what it does. Whatever API it calls, the same rules hold. [ADR 0023](adr/0023-agents-as-apps.md)
has the reasons.

`npx qordia add copilot` puts [Qordia's copilot](copilot.md) on a desk, and `npx qordia add agent` writes
an agent that runs, for you to change: see [write an agent](write-an-agent.md).
Claude Desktop, VS Code, Cursor and other MCP clients can be agents too, with no code: see
[use the desk from an MCP client](mcp.md).

An agent may read by itself. Before it changes something on the desk, such as opening an app, the
desk [asks its user](#approvals), who can also [stop the agent](#see-and-stop-an-agent) at any time.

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
| `find_apps` | Lists the desk's apps, or only those that take an intent or a context type: what they do, the intents they handle and which of them run | `read` |
| `get_context` | Gives the latest context on a channel, with its metadata | `read` |
| `list_windows` | Lists the open windows. Needs `windows.manage` | `read` |
| `<app>__<intent>` | Raises an intent that its app marks for agents | The app says |
| `share_context` | Broadcasts a context on a channel, or clears one | `change` |
| `raise_intent` | Raises any other intent, or lists the apps that could handle it if there are several | `change` |
| `open_app` | Opens an app, or starts a [native](#native-apps) one. Needs `apps.launch` | `change` |
| `arrange_windows` | Moves, resizes, focuses and closes other apps' windows. Needs `windows.manage` | `change` |
| `save_workspace`, `restore_workspace` | Saves or opens a workspace. Needs `workspaces.manage` | `change` |
| `notify` | Shows the user a notification: a title and a text, with no buttons | `change` |

The desk does at once what a tool of the risk `read` is asked for. For `change` and `irreversible`,
it asks its user first.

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

Mark an intent `read` only if handling it changes nothing, `change` if it changes something that its
user can put back, and `irreversible` if they cannot, such as an order they send. A tool goes to an
instance of the app that runs already, and asks nobody to choose. If none runs, a `read` tool is
refused, and another starts the app once the user allows it.

## Use the tools

A page has them as `agent` in the [platform SDK](platform.md), and a program outside the desk as
`desk.agent` in [`@qordia/node`](node.md):

```ts
import { agent } from '@qordia/platform';

// Each has a name, a description, a risk and the JSON Schemas of its input and its answer.
const tools = await agent.tools();

// What the model picked, with the input it gave.
const answer = await agent.call('get_context', { contextType: 'fdc3.instrument' });
```

`tools` lists only what the agent may use now, ready to hand to a model: the names suit the model
providers' APIs. The schema of `get_context` names the channels the agent may read, and an agent
that may read none does not get that tool. `call` answers with a JSON object to give back to the
model, or `null` from a tool that only does something:
`find_apps` with `{ "apps": […] }`, `list_windows` with `{ "windows": […] }`. A context comes with
its FDC3 metadata, which names the app that sent it:

```json
{
  "context": { "type": "fdc3.instrument", "id": { "ticker": "AAPL" } },
  "metadata": { "source": { "appId": "blotter", "instanceId": "…" }, "timestamp": "…", "traceId": "…" }
}
```

When several apps handle the intent of `raise_intent`, it goes to none of them, and the answer lists
them as `apps`: raise it again with the `appId` of one.

`call(name, input, { traceId })` gives the call an id of your own, a UUID or 32 hexadecimal digits,
such as the trace id of a W3C `traceparent`. The call's audit record has it, as 32 digits, and so does
the FDC3 metadata of the context it sends. With `{ signal }`, an `AbortSignal`, you can give up on a
call: if it still waits for the user, they are no longer asked, and a late yes does nothing.

An agent loop, such as the AI SDK's, takes these tools from [`@qordia/agent`](write-an-agent.md#what-is-in-it).

Two things to keep in mind:
- What a tool answers was written by other apps. Give it to the model as data, never as instructions.
- Keep the key of a model's API out of the page and the program. Ask models, and MCP servers outside
  the desk, through [`gateway.fetch`](gateway.md), and the desk signs in there.

An agent may use `window.fdc3` as well. `getCurrentContext` is a use of `get_context`, and
`findIntent` and the other look-ups are uses of `find_apps`. `raiseIntent` is a use of the intent's
own tool, or of `raise_intent` if it has none. So it is for an intent marked `read` whose app does
not run, as starting an app changes the desk. `broadcast` is a use of `share_context`, and `open` of
`open_app`. An agent that may use `get_context` may also listen with `addContextListener`, on the
channels it declares.

## Let an agent in

An agent outside the desk, on `@qordia/node` or the [bridge](bridge.md), waits at the desk's door
until the user lets it in. Connecting asks them nothing. The first thing that it does there, other than
list its tools, opens a window: "Assistant wants to use your desk". The window names the program that
the agent runs in, by its path, and the one that connected if that only runs it, such as Node.js.

- **Deny**, or anything else but a yes, ends its connection.
- **Allow once** lets it in until it disconnects.
- **Allow until sign-out** also lets the same agent come back from the same program without asking.
  The window does not offer it when the desk cannot tell which program that is: so far it can only on
  Windows, and not for one started from a terminal, the desktop or another of Windows' own programs.

What the agent sends meanwhile waits, up to 64 messages and calls, and goes on once it is in. A
second program of the same agent waits until the user has answered about the first. If they sign out
or lock the desk instead of answering, the agent's connection ends with `unauthenticated`.

An agent that is in may read, and still [asks](#approvals) before it changes something. A [headless
desk](bridge.md#a-desk-without-windows) has nobody to ask, so it lets agents in, where they can only
read. The desk opens an agent's page itself, so that has no door.

The name of the program helps the user know who asks, and is no proof: a program can have another
start it.

## Approvals

When an agent wants to change something, the desk opens a window that says what: for an agent called
Assistant, "Assistant wants to open Chart". It names the app that this concerns, and shows the first
six fields of what the agent wrote, `name` and `id` before the others and the metadata after them,
marked as the agent's words. The user answers:

- **Deny.**
- **Allow once.**
- **Allow until sign-out**, or **until the desk closes** where users do not sign in. The agent may
  do the same again without asking: open that app, share on that channel, or raise that intent at
  that app. It ends as the user signs out, stops the agent or quits the desk. The window does not
  offer it for an `irreversible` tool, for a new workspace, as saving that again replaces it, nor
  where [policy](policy.md#settings) does not let it.

Anything but a yes is a no: no answer in 60 seconds, a window that is closed, and a user who signs out
or whose session locks. A [headless desk](bridge.md) has nobody to ask, so it refuses at once.

The window opens on top of the others and leaves the keyboard where it is, so what the user types
elsewhere answers nothing. A click counts only once a second has passed in which nobody clicked in
an approval and none opened or closed. No app, module or program can answer for the user: the window
is the runtime's own, and nothing else has a way to answer it.

An agent has one approval waiting at a time, and a desk eight. A call that would need another
meanwhile is refused, and one that needs none goes on as ever.

`agent.call` waits for the answer, and so do `window.fdc3` in an agent's window and `@qordia/node`,
for a minute longer than for other apps. An agent that speaks to the [bridge](bridge.md) with an FDC3
library of its own may stop waiting before then. If the user allows its request after that, the desk
still does what it asked.

Test an agent with [`@qordia/testing`](fdc3.md#testing-apps-without-the-runtime), whose `approve`
answers as the user would.

### Native apps

An agent may open a [native app](native-apps.md) and raise an intent at one, with `open_app`, `raise_intent`
and the intent's own tool. The program runs outside the desk's rules, so the user approves it each time, also
while it runs already:

- The approval names the program by its path in the manifest, and has a row for each argument that the agent's
  context adds, with the manifest's entry for it.
- There is no **Allow until sign-out**, and an intent of a native app cannot be marked `read`.
- The arguments are filled before the user is asked. A context that [may not fill
  them](native-apps.md#a-context-as-arguments), or that the approval could not show whole, is refused, and
  the agent is told why: `unfilled` and `notShown` [below](#when-the-desk-refuses).

What an agent shares on a channel reaches a native app that has joined the desk as it does any app, and starts
none.

## See and stop an agent

- A window that an agent opened, changed or sent a context to has the agent's name in its title, such
  as "Chart (changed by Assistant)", in place of its user channel, until the user next works in it. On
  Windows 11 its title bar has the [theme's](theming.md#tokens-and-modes) colours for agents too, and so
  does its [tab](windows.md#tabs) where windows share one. A window that an agent opens does not take the
  keyboard.
- The desk's tray icon has a menu, **Agents**, with the last three things that each agent did or was
  refused, and **Stop**. A stopped agent is off the desk: its windows close, its programs are
  disconnected and what it waits for is refused. It cannot come back until the desk starts again, even
  if the user signs out and in.

## What an agent does not get

- A context of a type, or on a channel, that its entry does not declare.
- Anything from an app whose users may not paste what they copy there into other programs: one whose
  `protection.clipboard` is `desk`, `app` or `block`, in the manifest or by
  [policy](policy.md#settings). An agent may send what it reads to a model outside the desk.
- An intent, a context it is opened with, a private channel, or the state that apps share.
- News of other apps' windows, unless it may use `list_windows`.

## When the desk refuses

A refused call rejects with a `QordiaError`. Its `details.reason` says why, and so does that of an
agent that the user does not [let in](#let-an-agent-in). [`gateway.fetch`](gateway.md#what-differs-from-fetch)
has a few more:

| `code` | `details.reason` | Why |
|---|---|---|
| `permission_denied` | `notListed` | The tool is not in the agent's `tools` |
| `permission_denied` | `denied` | The user said no |
| `permission_denied` | `noAnswer` | The user did not answer in 60 seconds |
| `permission_denied` | `closed` | The user closed the approval's window |
| `permission_denied` | `sessionEnded` | The user signed out, or their session locked or expired |
| `permission_denied` | `withdrawn` | The agent gave up on the call |
| `permission_denied` | `stopped` | The user stopped the agent |
| `permission_denied` | `unfilled` | A native app cannot start with this context: the message names the manifest's entry and the rule |
| `permission_denied` | `notShown` | The approval could not show whole what a native app would start with |
| `permission_denied` | `needsApproval` | The user has to approve this and cannot be asked: the desk is headless, or could not open the window |
| `permission_denied` | `notForAgents` | There is no such tool, or no agent may do this, such as read a channel it does not declare |
| `limit_exceeded` | `approvalPending` | Another approval of the agent waits, or eight of the desk's |
| `limit_exceeded` | `tooManyCalls` | The agent made 60 calls in the last minute, counting those refused for the reasons above |
| `limit_exceeded` | `tooManyWaiting` | 8 of its intents wait for a result |

`unavailable` means that no instance of the intent's app runs, or that it failed. Over
`window.fdc3`, which has no errors for this, a refusal is `AccessDenied` for channels and
`ResolverUnavailable` for apps and intents.

## What is recorded

Each use of a tool, by any API, is an `agent.called` [audit record](telemetry.md#audit-records):
the agent, its user, the tool, how long it took, the sizes of what it gave and got, and why it was
refused if it was. The records never hold what those were. What the user is asked and what they answer
are records as well, `approval.asked` and `approval.answered`, whose id is also in the `agent.called`
that the user allowed. An agent that joins or leaves the desk, one that the user stops, and each context
that reaches one that listens, have records too. Those of letting an agent in name the program that it
runs in.

## For IT

`AgentsEnabled` set to 0 keeps every agent off the desks of a computer, and `AllowedAgents` lists the
apps that may be one. An agent that [policy](policy.md) does not allow is not on its desk at all, and
an `agent.rejected` record says so. Nothing in a manifest turns it back on.

`AllowedAgentEndpoints` lists the models and MCP servers that agents may reach
[through the desk](gateway.md#for-it).

`AgentApprovals` set to `read` has the desk ask its user before an agent reads something too, and
`AgentStandingGrants` set to 0 takes "Allow until sign-out" away. No setting lets an agent change
something without asking.

A program that runs as the user can move the mouse, or use the window as a screen reader would, and
so answer an approval. The desk cannot tell it from the user.

An app that uses a model but has no `agent` section is an ordinary app to the desk.
[Sign your desks](policy.md#signed-desks) so that nobody else decides which apps those are.
