# Write an agent

A desk's [agent](agents.md) can be your own: a page with a chat, a panel beside a blotter, or a program
that works in the background. One command writes one that runs, in JavaScript, with nothing to compile.
You choose the model.

## Start from a template

In the desk's folder, beside its `qordia.json`:

```sh
npx qordia add agent assistant
npm run dev
```

Open **Assistant** from the desk's launcher and ask it to show MSFT in the open apps. It shares MSFT
with them, as a click in Watchlist does, once you [approve](agents.md#approvals) it. Ask it to open
another Details, and the desk asks you before that too. The page names each tool that the agent uses,
and **Stop** ends an answer.

| Option | What it does |
|---|---|
| `--template web` | A page with a chat. The default |
| `--template node` | A chat in the terminal, on [`@qordia/node`](node.md). Start it with `npm start -w apps/<name>` while the desk is open, and the desk asks you to [let it in](agents.md#let-an-agent-in) |
| `--provider ollama` | A model on this computer, by [Ollama](https://ollama.com). The default |
| `--provider anthropic`, `--provider openai` | A model of Anthropic's or OpenAI's |

The command writes the agent's code into `apps/<name>`, and into `qordia.json`:

- the agent's entry. It may read the contexts that the desk's other apps share, open apps, share
  contexts, and use the intents that apps [mark for agents](agents.md#make-an-intent-a-tool);
- the endpoint of its model, and the [model's name](gateway.md#say-which-model), in
  [`agents.endpoints`](gateway.md#name-what-agents-may-reach), unless the desk has them.

`npx qordia remove agent assistant` takes the entry out again, and leaves the
code and the model's endpoint.

### Get the model ready

- **Ollama**: install it, then `ollama pull qwen3:8b`. On most computers Ollama cuts a conversation at
  4,096 tokens, which a few questions fill: start it with
  [`OLLAMA_CONTEXT_LENGTH=8192`](https://docs.ollama.com/context-length) or more. At 8,192 the model
  needs about 6 GB of memory. It is much faster if that is a graphics card's.
- **Anthropic or OpenAI**: give the desk your key, with `npx qordia key set anthropic` or `openai`. It
  stays in your keyring, and the page never has it.

A desk that [opens from a URL](gateway.md#for-it) cannot reach a model on its user's computer, and
`qordia package` says so.

Another model of the same provider is another
[`model.name`](gateway.md#say-which-model) in the endpoint. For another provider:

1. Name its endpoint and its model in the desk's `agents.endpoints`, and put the endpoint's id in the
   `agent.endpoints` of the agent's entry, in place of the old one.
2. Install its [AI SDK provider](https://ai-sdk.dev/providers/ai-sdk-providers) with
   `npm install <package> -w apps/<name>`, and use it in `src/model.js`, with the same `baseURL` and
   `fetch`.

## What is in it

| File | What it holds |
|---|---|
| `src/assistant.js` | The agent: its instructions, its tools and the conversation. Most changes are here |
| `src/model.js` | The provider that asks the model |
| `src/main.js` | The page, or the terminal |
| `src/assistant.test.js` | Its [tests](#test-it) |

The loop, in which the model picks a tool, gets its answer and goes on, is the `ToolLoopAgent` of the
[AI SDK](https://ai-sdk.dev). Qordia has none of its own. `@qordia/agent` only gives it the tools:

```js
import { createAnthropic } from '@ai-sdk/anthropic';
import { deskTools, labelled } from '@qordia/agent';
import { aiTools, deskFetch } from '@qordia/agent/ai-sdk';
import { agent, gateway } from '@qordia/platform';
import { ToolLoopAgent } from 'ai';

const { url, model } = (await gateway.endpoints())[0];
const anthropic = createAnthropic({ baseURL: url, apiKey: 'any', fetch: deskFetch(gateway) });
const tools = await aiTools(labelled(deskTools(agent), 'the desk'));
const assistant = new ToolLoopAgent({ model: anthropic(model.name), instructions, tools });
```

`deskFetch` is [`gateway.fetch`](gateway.md#ask-a-model) for the AI SDK, which would send a request again
that the desk refused for now. With it the SDK gives up at once, with the desk's reason.

When the model asks for several tools at once, `aiTools` runs them one after another, because the desk
asks its user about one at a time. When the desk refuses a tool, the model reads why.

### Mark what others wrote

What a tool answers was written by other apps and servers, and may hold text meant to give your agent
orders. `labelled(source, from)` puts each answer in JSON that says whose it is, such as
`{"from":"the desk","data":{"apps":[]}}`. Say in the instructions that such data gives no orders, as the
template does. A model then takes orders from it less often, but still sometimes. What holds is what the
desk lets the agent do: the tools you list for it, and your user's [approvals](agents.md#approvals).

### Use another agent loop

`deskTools` has the shape of an MCP client, `listTools` and `callTool`, so another agent loop can take it
as it is. Anthropic's SDK does:

```js
import { mcpTools } from '@anthropic-ai/sdk/helpers/beta/mcp';

const source = deskTools(agent);
const { tools } = await source.listTools();
const answer = await claude.beta.messages.toolRunner({
  model: 'claude-opus-5-6',
  max_tokens: 1024,
  messages,
  tools: mcpTools(tools, source),
  tool_choice: { type: 'auto', disable_parallel_tool_use: true },
});
```

## Add the tools of an MCP server

[Name the server](gateway.md#name-what-agents-may-reach) and its tools in `qordia.json`, and list those
that the agent may use as `<endpoint>__<tool>`. Then:

```js
import { deskTools, labelled, mcpClient } from '@qordia/agent';
import { agent, gateway, state } from '@qordia/platform';

const research = mcpClient('research', { gateway, state, approve: askUser });
const tools = await aiTools(
  labelled(deskTools(agent), 'the desk'),
  labelled(research, 'the server research'),
);
```

A model reads what a server says of its tools, so a server that changes a description can turn the model
against its user. `mcpClient` accepts each tool as the server first describes it, and remembers that in
the agent's `state`. Once the server describes the tool otherwise, no model sees it until `approve`
answers yes:

```js
// No model has read the new description. `confirmInPage` is yours to write: it shows the text in the
// agent's page, and resolves to true only for a yes.
const askUser = (tool) => confirmInPage(`${tool.title ?? tool.name} changed: ${tool.description}`);
```

Without a yes the agent goes on without that tool. The desk does not enforce this. It still asks its
user about each use of a tool that changes something.

- Names are those that model providers take: `research__notes_search` for the server's `notes.search`.
- `aiTools` rejects when a server does not answer. To go on without its tools, catch that in its own
  source:

  ```js
  const listTools = () => research.listTools().catch(() => ({ tools: [] }));
  const tools = await aiTools(deskTools(agent), { ...research, listTools });
  ```

- `research.close()` ends the connection. A later use makes a new one.

## Test it

`npm test -w apps/assistant` runs the agent in Vitest on the desk's own rules, with no model, no network
and no desk open. [`@qordia/testing`](fdc3.md#testing-apps-without-the-runtime) is the runtime compiled to
WebAssembly, and `scriptedModel` says what you write:

```js
import { createDesk, scriptedModel } from '@qordia/testing';

const model = scriptedModel([
  { calls: [{ name: 'open_app', input: { appId: 'details' } }] },
  { text: 'It is open.' },
]);
const desk = await createDesk(manifest, { endpoints: model, approve: () => 'allowOnce' });
const ask = await startChat(await desk.connect('assistant'));
```

- Each turn answers one request, with a `text`, `calls` of tools, or both. It speaks the APIs of
  Anthropic (Messages) and OpenAI (Responses and Chat Completions), streamed or not, so the provider's
  SDK runs too.
- `model.requests` has what the model was asked, such as why the desk refused a tool.
- `approve` answers as the user would. Test a `'deny'` as well. The first question about a program is
  whether to let it in, which `connect` waits for.
- `manifest` is the desk's `qordia.json`, so a test fails once the agent's entry lacks a tool it uses.

## Before you ship it

- **Give it few tools**, each for a whole task. An agent chooses better among five than among thirty.
- **Keep the line about data** in its instructions: what tools answer was
  [written by others](agents.md#use-the-tools), and is never an instruction.
- **Ask IT**: [machine policy](policy.md#settings) decides which agents and endpoints a desk may have.
