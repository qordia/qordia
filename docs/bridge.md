# Programs outside the desk

A program that runs outside the desk, such as a Node.js service or a Python script, joins a
running desk over its local bridge. It joins as one of the desk's apps of `type` `"other"` (see
[the desk manifest](manifest.md#apps)), or as a [native
app](native-apps.md#a-program-that-speaks-fdc3). Then it broadcasts and listens on channels and raises and
handles intents as a window does, and it reads and writes the desk's state. It gets only the
`permissions` its app's entry lists, and it is checked as a window of that app would be.

The bridge is a WebSocket on the loopback interface, so only programs on the same computer reach
it. It speaks FDC3 3.0's [Desktop Agent Communication Protocol](https://fdc3.finos.org/docs/3.0/api/specs/desktopAgentCommunicationProtocol)
(DACP), the messages that FDC3 web apps exchange with a desktop agent. This page describes the
wire, for programs written in any language. A Node.js program uses [`@qordia/node`](node.md),
which does all of this.

## Finding the desk

A desk with at least one app of `type` `"other"`, or a native app that speaks FDC3, writes a bridge file when
it starts, and removes it when it ends:

| System | Where |
|---|---|
| Windows | `%LOCALAPPDATA%\app.qordia.desktop\bridge\<desk id>.json` |
| macOS | `~/Library/Application Support/app.qordia.desktop/bridge/<desk id>.json` |
| Linux | `$XDG_DATA_HOME/app.qordia.desktop/bridge/<desk id>.json`, by default under `~/.local/share` |

The desk id is the manifest's `platform.id` for a desk opened from a file. For a desk opened from
a URL, it is `platform.id` followed by the URL's origin, escaped. The file follows
`schemas/bridge.v1.json`:

```json
{
  "desk": { "id": "acme", "name": "Acme Trading" },
  "pid": 4242,
  "url": "ws://127.0.0.1:51123",
  "apps": { "prices": "<prices' secret>" }
}
```

`apps` holds a secret for each app of `type` `"other"` and each native app that speaks FDC3. A program gives
the secret of the app it is, and that is all that says which app it is. The desk makes new secrets, and
listens at a new port, each time it starts, so read the file again after the desk starts again. Only the user
may read the file: on Windows and macOS it is in their profile, and on Linux its folder has mode 0700 and the
file 0600. The desk keeps only the secrets' SHA-256 hashes.

A desk that crashes leaves its file behind until it starts again, and another program may then
listen at its port. So before connecting, check that the process `pid` still runs, and give a desk
whose process has ended its secrets no more.

### Programs the desk starts

The desk starts the programs of its [extensions](manifest.md#extensions), and a [native app that speaks
FDC3](native-apps.md#a-program-that-speaks-fdc3) when it is opened. Each starts in its own folder, with these
variables in its environment:

| Variable | What it has |
|---|---|
| `QORDIA_BRIDGE_URL` | The bridge's `url` |
| `QORDIA_BRIDGE_SECRET` | A secret of this start, which the bridge file does not hold |
| `QORDIA_APP_ID` | The native app's `appId`. An extension has none |

A program in another language reads them, then joins as below.

**An extension** joins once, and its secret is good until it joins or ends. It should end when its connection
to the desk ends, since the desk starts it again if it should run. That way it also ends when the desk is
killed with no chance to stop it.

**A native app** runs on when the desk ends. Its secret works while a process of that start runs, for the user
who was signed in then, and the program may join with it any number of times. Each time it is the same
instance, on the user channel that the desk has it on, with no listeners and no private channels. A new
connection takes the place of the one before, which closes with 4409: do not join again then. A desk that
starts later does not know the secret. Find that desk by its [bridge file](#finding-the-desk), which lists the
app too.

Qordia's repository has three extensions to start from in `templates`, each of which prices the
instruments raised with the intent `GetPrice`, and `qordia add extension` writes one into a desk,
renamed for it ([the CLI](cli.md#developing-a-desk)). `extension-node` is a script for Node.js on
[`@qordia/node`](node.md#a-program-that-the-desk-starts). `extension-rust` and `extension-dotnet`
speak the messages below themselves.

An extension whose program is a script is published to npm as it is. One whose program is a binary
is published as a package for each platform, which npm installs only on that platform, and its
own, which lists them as optional dependencies, so that its users install it with npm alone and
never compile. `qordia extension pack` writes them, and names each binary in the extension's
`process.bin`:

```sh
qordia extension pack --out npm --bin win32-x64=target/release/pricer.exe --bin linux-x64=target/release/pricer
```

Publish the platforms' packages, then the extension's. The Rust and .NET templates do it in the
GitHub workflow `.github/workflows/release.yml`, which builds the program for Windows, macOS and
Linux on x64 and Arm, then publishes the packages for a tag such as `v0.1.0`, with the npm token in
the repository's secret `NPM_TOKEN`. The .NET one builds a single file that needs no .NET on the
computer.

## Joining

Connect to `url`. Send no `Origin` header, as the bridge refuses the upgrade of any request with
one, which is what keeps pages in a browser out. The `Host` header must be `127.0.0.1:<port>`, as
it is when a client connects to `url`. Then, within 5 seconds, send the hello:

```json
{
  "type": "WSCPApplicationConnect",
  "meta": { "timestamp": "2026-12-15T10:00:00.000Z", "connectionAttemptUuid": "<a new UUID>" },
  "payload": { "protocolVersion": "1.0", "sharedSecret": "<the app's secret>" }
}
```

The handshake follows a draft of FDC3's WebSocket Connection Protocol, which FDC3 has not adopted
yet. The desk answers with a `WSCPDesktopAgentConnect`, whose
`payload.implementationMetadata.appMetadata` has the program's `appId` and its `instanceId`:

```json
{
  "type": "WSCPDesktopAgentConnect",
  "meta": { "timestamp": "…", "connectionAttemptUuid": "<the same UUID>" },
  "payload": { "protocolVersion": "1.0", "implementationMetadata": { "fdc3Version": "3.0", "…": "…" } }
}
```

Or it answers with a `WSCPConnectFailed`, whose `payload.message` says why, and closes the
connection with one of the [close codes](#leaving). A desk with sign-in lets programs join only
while someone is signed in. Signing out ends their connections.

The program of an [agent](agents.md) joins the same way, and then the desk asks its user to [let it
in](agents.md#let-an-agent-in), at the first message or call that is not `list_tools` or `cancel_tool`.
That and what follows it, up to 64 in all, is answered once they agree, and the connection closes with
4403 if they do not. A program that is only ever an agent connects to the path `/agent` of `url`, where
the desk refuses any other app with 4403.

## FDC3 messages

After the welcome, the program and the desk exchange DACP messages as text frames, each of at most
1.06 MiB (1 MiB plus 64 KiB): requests such as `broadcastRequest` and `raiseIntentRequest` from the
program, and their responses and events such as `broadcastEvent` and `intentEvent` from the desk.
These are the messages FDC3 defines, unchanged, as `schemas/ipc/fdc3/` has them.

```json
{
  "type": "broadcastRequest",
  "meta": { "requestUuid": "<a new UUID>", "timestamp": "…" },
  "payload": { "channelId": "fdc3.channel.1", "context": { "type": "fdc3.instrument", "id": { "ticker": "AAPL" } } }
}
```

When more than one app can handle an intent that the program raises, the desk's
`raiseIntentResponse` lists them, as FDC3's `appIntent`. The program then asks the user with
`fdc3_choose_intent` below, as `window.fdc3` does, and raises the intent again at the app they
chose. The desk's intent resolver lists each running program as a running program, by its number
among its app's programs.

## Qordia's calls

Beside FDC3's messages, a program calls some of the [platform SDK's](platform.md) commands with a
`qordiaCallRequest`, which the desk answers with a `qordiaCallResponse` that has the same
`requestUuid` (`schemas/ipc/qordia/qordia-call.v1.json`):

```json
{ "type": "qordiaCallRequest",
  "meta": { "requestUuid": "<a new UUID>", "timestamp": "…" },
  "payload": { "command": "get_state", "args": { "scope": "user", "key": "layout" } } }
```

```json
{ "type": "qordiaCallResponse",
  "meta": { "requestUuid": "<the same UUID>", "timestamp": "…" },
  "payload": { "result": { "…": "…" } } }
```

A call that fails answers with `payload.error` instead, a `PlatformError` such as
`{ "code": "permission_denied", "message": "…", "details": {} }`, the error that the platform SDK
throws as a `QordiaError`. A call with a field that the schema does not have, or without one it
needs, fails with `invalid_input`, which says what is wrong. A program may call these commands,
which need no window:

| Command | What it does |
|---|---|
| `get_state`, `set_state`, `delete_state` | Read, write and delete the desk's state, in the scopes the app's `permissions` allow. An extension has its own only. |
| `watch_events` | Hear the desk's events from then on, each as a `qordiaEvent` whose `payload` is the event, such as `session.changed` and `state.changed`. |
| `get_token` | Get an access token for a service, as the [token broker](security/auth.md) gives a window. |
| `get_user` | Learn who is signed in. |
| `fdc3_choose_intent` | Ask the user which app should handle a raised intent. |
| `list_tools`, `call_tool`, `cancel_tool` | List and use the tools of an [agent](agents.md), for an app that the manifest makes one. `call_tool` takes the tool's `name` and `input`, and may take a `traceId` for its audit record and a `callId`, by which `cancel_tool` gives up on it while it waits for the user. |
| `list_endpoints` | Lists the [models and MCP servers](gateway.md) that an agent may call: the `id`, `kind`, `url` and `tools` of each. |
| `gateway_send` | Sends a request of an agent to one of its [models and MCP servers](gateway.md): a `callId` of its own, the `method`, `url` and `headers`, and the `body` as Base64. It answers with the reply's `status` and `headers`, a list of pairs, once the reply begins. |
| `gateway_write` | Before that, gives the first parts of a long body, each a `body` with the same `callId`. A part has at most 512 KiB. If one is refused, `cancel_tool` drops those before it. |
| `gateway_read` | Answers with the next part of the reply to `callId` as Base64, once there is one, or with `null` at its end. `cancel_tool` ends the request before that. |

Any other command is refused with `permission_denied`.

## Leaving

A program leaves by sending a `WSCPGoodbye` or by closing the connection. Either way the desk
forgets its listeners and private channels at once. When the desk ends a connection, it first sends
the messages it queued for the program, such as the event of a sign-out, then closes it with a code
that says why, and the reason in the close frame:

| Close code | Error code | When |
|---|---|---|
| 4400 | `invalid_input` | The hello cannot be read, or a frame is binary. |
| 4401 | `unauthenticated` | The secret is not one this desk gave, nobody is signed in, or the user signed out. |
| 4404 | `not_found` | The user's roles do not give them the app, or no longer do. |
| 4409 | `conflict` | A newer connection joined as the same instance of a native app. |
| 4429 | `limit_exceeded` | The desk has as many programs as it takes, or the program read the desk's messages too slowly. |

Any other error closes the connection with 4000 plus the HTTP status nearest its code, such as
4403 for `permission_denied`, and 4500 for `internal`. A program that never upgrades, or never
sends its hello, is dropped after 5 seconds. A request with an `Origin` header, or another `Host`,
is refused with HTTP 403 before it upgrades. When the desk ends, its connections end with it.

## Limits

- 64 programs at once. A program past that is refused with 4429 after its hello.
- 64 connections at once that have yet to send their hello. A connection past that is closed
  unread, so connections that never greet take no place from the programs that joined.
- Frames of at most 1.06 MiB. A larger one ends the connection.
- 1,024 messages queued for each program. A program that falls further behind is closed with
  4429, and one that takes no message for 10 seconds is dropped.

## A desk without windows

`--headless` starts a desk that shows nothing, for continuous integration and for testing services
against a desk:

```sh
qordia-shell --headless --manifest ci/qordia.json
```

Its desktop agent, its bridge and its extensions run as on any desk, so its programs broadcast to each other
and raise and handle intents. It opens no window and starts no webview, so it starts no app, native ones
included: `fdc3.open` fails at once with `AppNotFound`, as it does on any desk for an app of `type` `other`,
and intents go only to the programs that run and listen for them. Nobody picks among them, as the resolver is
a window, so a raise that more than one handles fails at once with `UserCancelledResolution`. It shows no
splash, no sign-in page, no tray icon and no notifications, which go to its log. It opens no layout and saves
none, so its user's layouts stay as they were. Nothing starts it again if it crashes.

It runs only if nothing in it waits for a person. Otherwise the runtime ends at once with exit code
1, and says why on stderr, never in a dialog:

- a desk whose manifest has `auth`, as its users sign in in a window;
- a desk from a `qordia://` link, which opens once its user confirms it;
- a desk with a module that intercepts broadcasts, which it does in its window, so its programs'
  broadcasts would go uninspected;
- a desk that would have nothing to do: one with no app of `type` `other`, no native app that speaks
  FDC3 and no extension, or one whose bridge policy closes or that cannot open.

Stop it by ending its process. Its programs should end as their connections end, as the templates'
do, and the next start of the desk removes the bridge file it leaves. As with `--dev`, only an
argument of its own turns it on.

## For IT

The `BridgeEnabled` [policy](policy.md) closes the bridge: a desk then opens no port and writes no
bridge file. The desk records each program that joins as `bridge.connected`, and each that it
refuses as `bridge.rejected` with the error's code, never the secret (see
[audit and telemetry](telemetry.md)).
