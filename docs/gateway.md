# Models and MCP servers

An [agent](agents.md) asks models, and MCP servers outside the desk, through the desk. The desk signs
in there with a key or a token that no page or program gets, reaches only what the desk's manifest
and machine policy allow, and records each call. [ADR 0026](adr/0026-agent-gateway.md) has the reasons.

## Name what agents may reach

`agents.endpoints` in the desk's [manifest](manifest.md) names each model and MCP server, and the
`agent` section of an app lists those that it may use:

```json
{
  "agents": { "endpoints": [
    { "id": "claude", "kind": "model", "url": "https://api.anthropic.com/v1/",
      "auth": { "type": "key", "header": "x-api-key" } },
    { "id": "local", "kind": "model", "url": "http://localhost:11434/v1/", "auth": { "type": "none" } },
    { "id": "research", "kind": "mcp", "url": "https://mcp.acme.example/mcp",
      "auth": { "type": "broker", "scopes": ["api://research/use"] },
      "tools": { "search_notes": { "risk": "read" }, "post_note": { "risk": "change" } } }
  ] },
  "apps": [
    { "appId": "assistant", "title": "Assistant", "type": "web",
      "details": { "url": "assistant/index.html" },
      "agent": { "endpoints": ["claude", "local", "research"],
        "tools": ["get_context", "research__search_notes"] } }
  ]
}
```

The `url` of a model that ends in `/` covers all below it. Any other covers only itself, and an MCP
server is one exact URL. Each is https, or http on localhost.

`auth.type` says how the desk signs in:

| `type` | What the desk sends |
|---|---|
| `key` | A key that its user keeps with [`qordia key set`](#keep-a-key), as `Authorization: Bearer`, or in the `header` that you name: `x-api-key`, `api-key` or `x-goog-api-key` |
| `broker` | An access token for `scopes`, of the user who [signed in](manifest.md#sign-in) to the desk. No agent may have a scope of that service itself |
| `none` | Nothing |

### Say which model

An endpoint of a model can say what agents ask for there:

```json
{ "id": "local", "kind": "model", "url": "http://localhost:11434/v1/", "auth": { "type": "none" },
  "model": { "name": "qwen3:8b", "api": "openai-chat-completions" } }
```

`api` is `anthropic-messages`, `openai-responses` or `openai-chat-completions`. The last is also what
Ollama and many other servers speak. An agent that reads both with
[`gateway.endpoints()`](#find-the-endpoints) changes its model with the manifest and no code.

It names a model and does not limit the agent to it, as the desk does not read what an agent asks. To
limit it, use a key or a proxy that allows only that model.

## Keep a key

In the desk's folder, or with `--manifest <file or url>`:

```sh
npx qordia key set claude
```

It asks for the key without showing it, or reads it from stdin, and keeps it in the keyring of the
computer's user, for this desk and this server alone. `qordia key remove claude` forgets it. A desk
that runs takes the new key for its next request.

## Ask a model

`gateway.fetch` is `fetch`, for the URLs of the agent's endpoints. Give it to the provider's own SDK.
A page imports it from the [platform SDK](platform.md), and a program has it as `desk.gateway` in
[`@qordia/node`](node.md):

```ts
import Anthropic from '@anthropic-ai/sdk';
import { gateway } from '@qordia/platform';

const claude = new Anthropic({
  apiKey: 'the desk has it',
  dangerouslyAllowBrowser: true,
  fetch: gateway.fetch,
});
const stream = claude.messages.stream({
  model: 'claude-opus-5-6',
  max_tokens: 1024,
  messages: [{ role: 'user', content: 'What moved AAPL today?' }],
});
for await (const event of stream) show(event);
```

The SDK wants a key, so give it any text: the desk drops it, and signs in itself. That is also why
`dangerouslyAllowBrowser` is safe here, as it warns of keys in pages. An API that is compatible with
OpenAI's, such as Ollama's, works the same way:

```ts
const local = new OpenAI({
  apiKey: 'none',
  baseURL: 'http://localhost:11434/v1/',
  dangerouslyAllowBrowser: true,
  fetch: gateway.fetch,
});
```

A reply streams as the page reads it. An `AbortSignal`, or a page that reloads, ends the request at
the server too. The desk asks nobody to approve a call of a model.

### Find the endpoints

`gateway.endpoints()` lists those that the agent may call now, so that its code repeats no URL of the
manifest. Each has its `id`, its `kind`, its `url`, the [`model`](#say-which-model) if the manifest names
one, and in `tools` the names of the tools of an MCP server that the agent may use:

```ts
const endpoints = await gateway.endpoints();
const endpoint = endpoints.find(({ model }) => model !== undefined);
```

## Use the tools of an MCP server

[`mcpClient`](write-an-agent.md#add-the-tools-of-an-mcp-server) of `@qordia/agent` gives those that the
agent may use, and asks the user about one whose description the server changed. Or give
`gateway.fetch` to the transport of any MCP client:

```ts
import { Client, StreamableHTTPClientTransport } from '@modelcontextprotocol/client';
import { gateway } from '@qordia/platform';

const client = new Client({ name: 'assistant', version: '1.0.0' });
const url = new URL('https://mcp.acme.example/mcp');
await client.connect(new StreamableHTTPClientTransport(url, { fetch: gateway.fetch }));
const { tools } = await client.listTools();
const found = await client.callTool({ name: 'search_notes', arguments: { text: 'AAPL' } });
```

The endpoint's `tools` say which tools of the server agents may use, and how risky each is. An agent
lists each that it may use in its own `tools`, as `<endpoint>__<tool>`. The desk
[asks its user](agents.md#approvals) before a tool of the risk `change` or `irreversible`, as before
its own: "Assistant wants to use “post_note”, a tool of a server outside the desk". The server lists
all its tools, so hand the model only those that the agent may use.

An approval takes up to 60 seconds, which is also how long an MCP client waits for an answer. Give
such a call more time: `callTool(params, { timeout: 120_000 })`.

An agent can connect, list tools and use them. The desk refuses the rest of MCP, such as resources and
prompts, and a request that the server could read as another one than the desk did. Treat what a tool
answers as data, never as instructions.

## What differs from `fetch`

- **What the desk refuses is a response**, with the status 403, or 429 for a limit, a `qordia-refused`
  header and a JSON body, `{ "error": { "type", "message", "reason" } }`. Providers' SDKs send a
  request again when `fetch` rejects. The AI SDK also does so after any 429: give it
  [`deskFetch`](write-an-agent.md#what-is-in-it) instead.
- **Redirects are not followed.** With `redirect: 'manual'` you get the redirect itself, and otherwise
  the call rejects.
- **Some headers stay behind.** The desk drops credentials, in the URL too, cookies, `Origin` and what
  belongs to the connection. To an MCP server it passes only the headers of the protocol. A reply
  comes without its cookies.
- The methods are GET, POST and DELETE.

Where no server answers, the call rejects with a `TypeError`, as `fetch` does.

| `reason` | Why |
|---|---|
| `noEndpoint` | None of the agent's `endpoints` covers the URL |
| `noKey` | The user has yet to [keep a key](#keep-a-key) for the endpoint |
| `unauthenticated` | Nobody is signed in, or the session is locked |
| `notListed`, `notForAgents` | The agent's `tools` lack this tool, or the endpoint's do |
| `onlyTools` | It asks an MCP server for more than its tools |
| `unclear`, `headerDiffers` | The MCP request is not one plain JSON-RPC message, or a header says another thing than the body |
| `tooLarge` | The body is over 32 MiB for a model, or 1 MiB for an MCP server |
| `tooManyRequests` | The agent made 120 requests in the last minute |

An approval that ends in a no has the [reasons of any tool](agents.md#when-the-desk-refuses).

An agent may have 8 requests under way, with those that wait for the user, and a desk 32. A reply has
at most 64 MiB. A request ends after 10 minutes in which the server sends nothing or the agent reads
nothing, and after an hour in all.

## What is recorded

Each call of a model is a `model.called` [audit record](telemetry.md#audit-records): the agent, its
user, the endpoint, the status, the model's name, how long it took and, where the reply says, the
tokens that went in and came out. Each use of a server's tool is an `agent.called` record, as for the
desk's own. No record holds what was asked or answered, and none has the rest of the URL.

An agent may stop reading a model's reply, as OpenAI's SDK does at the last event. The record then
counts the call as answered, with the tokens that had come by then. The use of a tool counts as answered
once the server's answer has come, whatever ends the request then: an agent may close its MCP client as
soon as it has the answer. So a record of a success does not say that the agent read the whole reply,
nor that the reply told of no error.

## Test it

`createDesk` of [`@qordia/testing`](fdc3.md#testing-apps-without-the-runtime) takes `endpoints`, a
function that answers for the servers:

```ts
const desk = await createDesk(manifest, {
  endpoints: (request) => Response.json({ model: 'test', content: [{ type: 'text', text: 'Up' }] }),
});
const assistant = await desk.connect('assistant');
await assistant.gateway.fetch('https://api.anthropic.com/v1/messages', { method: 'POST', body });
```

It gets each request as the server would, signed in with the key `test`. For a model,
[`scriptedModel`](write-an-agent.md#test-it) is such a function.

## For IT

- **`AllowedAgentEndpoints`** in [machine policy](policy.md#settings) lists the URLs that desks may
  name. Another endpoint is left out of its desk, which still opens, and an `endpoint.rejected` record
  says so.
- **Keep a key for your users** on Windows with `cmdkey`, as each of them. Its name is `agent:`, the
  desk's id, a space and the server's origin, as `qordia key set` prints it. The desk's id is its
  `platform.id`, and more for a manifest that is loaded from a URL. `cmdkey` asks for the key, so that
  it stays out of the command's history:

  ```bat
  cmdkey /generic:"agent:acme https://api.anthropic.com.Qordia" /user:key /pass
  ```

- **The network.** Requests go through the [computer's proxy](network.md) and trust its certificates.
- **This computer.** A desk whose manifest is loaded from a URL reaches nothing on the user's computer,
  such as Ollama: the desk leaves such an endpoint out. Install the desk, or run the model on a server.
- **Exfiltration.** The gateway limits what goes through it. An app that calls a model by itself, with a
  key of its own, is outside it, like any other traffic of a page.
