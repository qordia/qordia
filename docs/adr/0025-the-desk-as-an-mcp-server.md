# 0025: The desk as an MCP server

- Status: accepted
- Date: 2026-12-24
- Milestone: AI3
- Changes: ADR 0019, where a program that has its app's secret is on the desk at once, and ADR 0024,
  where a headless desk refuses all that it would ask about

## Context

Since ADR 0023 and ADR 0024 an agent that somebody wrote for Qordia may read the desk and, once its
user agrees, change it. Most people who use an agent already have one: Claude Desktop, VS Code,
Cursor or their company's own. Those speak the Model Context Protocol (MCP), and start the servers
they use as programs of their own.

Such a program joins the desk over the bridge. The secret it gives is in a file that every program of
the same user can read, and the file holds the secrets of all the desk's `other` apps. For a pricing
service that was enough. For a program that a model drives, the person at the desk should know that it
is there, and which program it is.

## Decision

- **MCP stays out of the runtime.** `@qordia/mcp-server` is a Node.js program that an MCP client starts.
  It joins the desk through `@qordia/node` as an app with an `agent` section, and turns MCP's requests
  into the calls any agent makes. The tools, their schemas, the checks, the approvals and the records
  are the runtime's. MCP changes twice a year, and the runtime should not have to.
- **No new port.** The server talks to its client over its own input and output, and to the desk over
  the bridge.
- **An agent's program waits at the door.** Joining asks nothing, as MCP clients start their servers
  when they open, long before anybody uses one. At the door a program may list its tools, which is what
  the client needs to offer them. The first other thing it does has the desk ask the person whether to
  let it in, in the window of ADR 0024. What the program sends meanwhile waits in order, up to a limit.
  Until it is in, the desktop agent does not know of it, so nothing is shared with it, chosen or
  recorded as if it were on the desk.
- **A no ends the connection.** Then the program knows at once, whichever API it used, and there is one
  answer for each connection. One that comes back and does something is asked about again, as ADR 0024
  has no wait after a no. The tray lists agents at the door as well, so the person can stop one that
  keeps asking. A second program of an agent waits until the person has answered about the first. When
  they sign out or lock the desk instead, that is no answer, and the program may join again.
- **The window says which program it is, as far as the desk can tell.** Through `npx` the program that
  connects is always `node.exe`, which tells nobody anything. So the desk looks up the process behind
  the connection, then its parents, past shells and interpreters, and shows the first that is neither,
  with the one that connected beside it. A parent counts only if it started before its child, as Windows
  uses process ids again.
- **"Allow until sign-out" covers the agent and that program.** It is not offered where the desk cannot
  name one: when it was started from a terminal, the desktop or a service, as a yes would then cover
  whatever else is started from there. The desk knows those by a list. It also names no program in a
  drive's `Windows` folder, as those start others in more ways than a list can hold. An editor with a
  terminal in it counts as the program, and a yes covers what is started from that terminal too.
- **On macOS the desk does not name the program yet.** That needs a system call of its own, or a crate
  that reads every process's open files. The window says that it cannot tell.
- **A headless desk lets an agent in without asking.** Nobody is there to ask, and a service that only
  reads worked there before. This is the one place where "nobody to ask" does not mean no, and it opens
  nothing else: what changes something is still refused.
- **The names are advice, not a control.** A program of the same user can start itself below another, or
  read that program's memory. The desk does not defend against such a program, as it can already do what
  the user can. The control is the approval of each change, which ADR 0024 describes.
- **An app that is no agent cannot be joined as one.** The server connects at `/agent`, and there the
  desk refuses any other app, with a `bridge.rejected` record. The handshake itself stays as the FDC3
  draft has it.

## Consequences

- An agent on `@qordia/node` that ran without anybody at the desk now needs a yes each time the desk
  starts, or a headless desk.
- A program on an older `@qordia/node` works, as its first message is what asks. After a no it comes back
  and asks again, up to every 30 seconds, until the person stops it from the tray. This version ends
  instead.
- The person is asked twice for the first change: whether the agent may come in, and whether it may do
  that. An MCP client may give up before both are answered. It then says so, and the server withdraws
  the question that is open, so a late yes does nothing.
- What `find_apps` and `list_windows` answer an agent is an object now, not an array.
