# Use the desk from Claude, VS Code or Cursor, over MCP

An app that speaks the [Model Context Protocol](https://modelcontextprotocol.io) (MCP), such as Claude
Desktop, can work on a desk: see what the user is looking at, open an app, or raise an intent. It does
so as one of the desk's [agents](agents.md), so the manifest says what it may do, the desk asks its
user before it changes anything, and every use of a tool has a record.

To write an agent of your own instead, see [write an agent](write-an-agent.md).

`@qordia/mcp-server` connects the two. The MCP client starts it, with Node.js 22 or later, and it joins
the desk that runs on the same computer. It opens no port, and nobody gives it a key.

## Set it up

In the desk's folder, beside its `qordia.json`:

```sh
npx qordia add agent claude --client claude --install
```

This does two things:

- It adds the app `claude` to the manifest, as an [agent](agents.md#make-an-app-an-agent). It may
  read what the desk's other apps share, open apps, share contexts and raise intents. Change its
  `agent.tools` and `interop` to give it more or less.
- It adds the server to the client's settings, beside what they hold. Without `--install` it only
  prints what to add. If the file is not JSON, or has another server of that name, nothing changes.

Then start the desk and the client again.

| `--client` | The client | Its settings |
|---|---|---|
| `claude` | Claude Desktop | `claude_desktop_config.json` in Claude's folder |
| `vscode` | VS Code, and Copilot's command line | `mcp-config.json` in `~/.copilot`, or in the folder that `COPILOT_HOME` names |
| `cursor` | Cursor | `~/.cursor/mcp.json` |
| `other` | Any other MCP client | Printed, for you to add |

The settings that it writes for Claude Desktop on Windows:

```json
{
  "mcpServers": {
    "qordia-my-desk": {
      "command": "cmd",
      "args": ["/c", "npx", "-y", "@qordia/mcp-server@0.1.0", "--app", "claude", "--desk", "my-desk"]
    }
  }
}
```

`--app` is the agent's id in the manifest, and `--desk` the desk's `platform.id`. A desk that opens
from a URL has another id, which its [bridge file](bridge.md#finding-the-desk) says: leave `--desk` out if
no other desk has the app. Elsewhere than on Windows the command is `npx` itself.

To undo both, run `npx qordia remove agent claude`.

### From the MCP Registry

Releases after 0.1.0-rc.3 are also in the [MCP Registry](https://registry.modelcontextprotocol.io), as
`io.github.qordia/mcp-server`, for clients that install servers from there. The client then asks for
`--app` and `--desk` itself. Choose the version of the desk's CLI, as the command above does. The desk
still needs the agent in its manifest, which this adds without setting any client up:

```sh
npx qordia add agent claude --client other
```

## The first use

The client starts the server as it opens, and that asks nobody anything. The first time that the
model uses one of the tools, the desk asks its user whether to let the client in:

- **Agent** is the app's title in the manifest.
- **Program** is the app that started the server, such as `Claude.exe`. The desk looks past shells and
  interpreters to find it. The window says so when it cannot tell, as always on macOS for now.
- **Through** is the program that connected, usually `node.exe`.

**Allow once** lasts until the client closes. **Allow until sign-out** lets the same agent and program
in again without asking. The names help the user to know what they started, but do not prove it:
another program of the same user could pose as one. So the desk still
[asks before each change](agents.md#approvals).

After a **Deny**, the model is told not to try again unless the user asks. If it does, the desk asks
again.

## What the client gets

**Tools.** Those in [the table of tools](agents.md#the-tools) that the agent's entry lists, and the
intents that apps mark for agents. A tool that only reads has the hint `readOnlyHint`, and one marked
`irreversible` has `destructiveHint`. The desk's own approvals do not depend on them.

**Resources.** Each channel that the agent may read is a resource, `desk://channels/<channel id>`: its
latest context, with the metadata that names the app it came from. Reading one is a use of
`get_context`. A client may subscribe to one. Once the user has answered the first question with a
yes, it hears of changes, every 5 seconds at most.

What tools and resources answer was written by other apps. The server tells the model to treat it as
data, never as instructions.

**A trace id.** Each result has one in its `_meta`, as `app.qordia/traceId`. It is in the call's
[`agent.called` record](telemetry.md#audit-records), and in the FDC3 metadata of the context that the
call sends. It is the trace of the client's `traceparent`, if it sent one.

A call that waits for the user tells a client that asks for progress so. When the client gives up on
it, the desk takes its question back.

The server speaks MCP 2026-07-28, and 2025-11-25 and older with clients that do.

## Test it

`mcpClientOf` of `@qordia/testing/mcp` gives an MCP client of a
[test desk](fdc3.md#testing-apps-without-the-runtime), so a test in Vitest sees what the client would:

```js
import { createDesk } from '@qordia/testing';
import { mcpClientOf } from '@qordia/testing/mcp';

const desk = await createDesk(manifest, { approve: () => 'allowOnce' });
const client = await mcpClientOf(await desk.connect('claude'));
const { tools } = await client.listTools();
```

## When it does not work

| What you see | Why |
|---|---|
| The client lists no tools | No desk runs that has the app. They come as the desk starts. The server's instructions say why, and so does its log. |
| `permission_denied` before any question | The app has no `agent` section, or machine policy has [no agents](agents.md#for-it). |
| `unavailable` | The desk closed. |
| `unauthenticated` | Nobody is signed in to the desk, or it is locked. |
| The desk asks each time the client opens | It cannot name the program, or machine policy sets `AgentStandingGrants` to 0. |
| The tools that change something are missing | The desk is [headless](bridge.md#a-desk-without-windows), so it has nobody to ask. |
| A tool is missing after the user's roles changed | The client asks for the list again when it starts. |

The desk writes a `bridge.rejected` [record](telemetry.md#audit-records) for a program that it does not
let join.
