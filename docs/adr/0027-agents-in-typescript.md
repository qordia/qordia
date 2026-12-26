# 0027: Agents in TypeScript

- Status: accepted
- Date: 2026-12-25
- Milestone: AI5
- Changes: nothing. It fills in what ADR 0026 left to AI5: the hash of outside tools' descriptions

## Context

A page or a program can be an agent since AI1, and can ask models and MCP servers since AI4. Each
author still has to turn the desk's tools into what their agent loop takes, tell a model why the desk
refused something, and notice when an MCP server changes what it says of a tool. There are many agent
loops, and the web changes its favourite often.

## Decision

- **`@qordia/agent` holds tools, and no agent loop.** `deskTools(agent)` gives the desk's tools and
  `mcpClient(endpoint)` those of an MCP server, both as `{ listTools, callTool }`. That is the shape of
  the MCP SDK's own client, so whatever takes the tools of an MCP client takes these, such as the
  helpers in Anthropic's SDK. `aiTools(...sources)`, in `@qordia/agent/ai-sdk`, gives them to the Vercel
  AI SDK, which is an optional peer dependency.
- **One mapping of the desk's tools to MCP.** `@qordia/mcp-server` uses `deskTools` too, and bundles
  it, so a model reads the same words of a refusal in a page, in a program and in Claude Desktop.
- **`mcpClient` offers tools, not the whole client.** The gateway passes nothing else of MCP, and the
  client underneath would let a caller go around the check of descriptions.
- **An outside tool is pinned as the server first describes it**: a SHA-256 of its name, title,
  description and schemas, in the agent's own state under `mcp-tools.<endpoint>`. The manifest already
  lists the tool, so somebody chose it.
  - `listTools` asks the person about a tool that changed, before any model sees its new text, and
    leaves it out unless they say yes. `callTool` lists again, and refuses a tool that is not as it was
    accepted, without asking: the model chose it by the old text.
  - Every listing is a request to the server. The MCP client keeps a list for as long as the server
    says, which would let a server hide a change.
  - A hash stays when its tool goes, so a tool cannot go away and come back as new.
  - One key of state holds an endpoint's hashes, as an app has 64 keys. Two windows of the agent can
    write over each other's, so each remembers what it saw and puts it back.
- **This helps the author; it is no rule of the desk's.** The runtime does not read replies (ADR 0026),
  so an agent that does without `mcpClient` does without the check. The question is the agent's own as
  well, asked in its page or terminal. The desk's approval window still asks about each use of a tool.
- **An agent can ask where its endpoints are.** `gateway.endpoints()` gives the id, kind, URL and tools of
  those that it may reach now. Without it an agent's code repeats the URLs of the manifest, and a change
  of endpoint is a change of code. It names only what the agent may already call, and a program outside
  the desk learns it only once the user has let that in.
- **The tools of one agent run one after another in the AI SDK**, though models ask for several at once.
  The desk has one approval window for an agent (ADR 0024) and refuses the second use meanwhile.
- **The templates are apps like the others that `qordia add` writes**: plain JavaScript, checked by
  JSDoc. `agent-web` is a page with a chat, `agent-node` a program with one in the terminal, and
  `agent-common` holds what both have: the agent on the AI SDK's `ToolLoopAgent`, its model and its tests.
- **A template's tests run the agent of the desk's own manifest**, on `@qordia/testing` with a scripted
  model. They fail when the manifest takes a tool away that the agent needs.
- **`scriptedModel` speaks the providers' wire formats** (Anthropic's Messages, and OpenAI's Responses
  and Chat Completions), so a test runs the provider's SDK and the gateway too, whichever agent loop it is for.

## Consequences

- An outside tool costs two requests for each use, of the 120 that an agent has in a minute.
- A server that keeps its words and changes what a tool does goes unnoticed. So does one that was
  hostile from its first listing.
- Hashes follow the user from computer to computer, as state does. A desk that policy keeps in memory
  forgets them when it ends, and trusts the next first listing.
- Some model providers refuse names with a dot, and names over 64 characters. So `mcpClient` writes `_`
  for each character but letters, digits, `_` and `-`, cuts a long name, and numbers a name that
  another tool has. The manifest and the audit records keep the server's name.
- An agent whose model is on this computer, as with Ollama, has none on a desk that a web server
  serves (ADR 0026). `qordia package` says so.
- The model's name and its provider's API are in the agent's code. AI6 wants to change them by the
  manifest alone, and decides whether an endpoint names them; `gateway.endpoints()` can then say so.
- AI7's views come from a tool's `_meta`, which stays in what `listTools` gives, and which the hash
  leaves out until something uses it.
