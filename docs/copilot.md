# The copilot

Qordia's copilot is an assistant for a desk: a chat in a window of its own, which sees what the desk's
apps share, and opens apps and shares contexts when you ask it to. It is one of the desk's
[agents](agents.md), so the desk asks you before it changes anything, and records what it does. You
choose the model. It is a page in an npm package, `@qordia/copilot`, that uses only Qordia's public
packages, and another agent can [take its place](#use-your-own-instead).

## Add it to a desk

In the desk's folder, beside its `qordia.json`:

```sh
npx qordia add copilot
npm run dev
```

| Option | What it does |
|---|---|
| `--provider ollama` | A model on this computer, by [Ollama](https://ollama.com). The default |
| `--provider anthropic`, `--provider openai` | A model of Anthropic's or OpenAI's |
| `--no-install` | Installs nothing, and prints the command that does |

It installs the package, and writes into `qordia.json` the app `copilot` and the endpoint of its model,
unless the desk has one of that provider. Then [get the model ready](write-an-agent.md#get-the-model-ready):
pull it with Ollama, or give the desk your key.

The copilot may read the contexts that the desk's other apps say they share, and use the intents that
they [mark for agents](agents.md#make-an-intent-a-tool). An app that is added later, or that says later
what it shares, is not in that list. Add its context types to `interop` in the copilot's entry, and its
tools to `agent.tools`.

`npx qordia remove agent copilot` takes it out again.

## Use it

Open **Copilot** from the launcher, and put its window on the channel of the apps you work with. If it is
on none, it joins the first one. Click a trade, a client or whatever your apps share, and ask:

> Open a chart for this.

The desk asks you in a window of its own, and the chart opens with that instrument once you allow it.
Above the answer the copilot lists each step it took, and which it did not take because you said no.

- **What it sees** is above the question: what is shared on its channel, and by which app. Clear **Let it
  see this** and it reads nothing from the channel. What it read before stays in the chat.
- **Stop** ends an answer. After 12 steps it stops by itself, says so, and goes on if you press
  **Go on**.
- **Chats** has the last 20, on every computer where the desk [keeps your state](save-state.md). One
  holds what your apps shared while it went on. Delete one there, or all of them.

## Choose its model

The copilot asks the first model that its entry lists in `agent.endpoints`, by the
[name and the API](gateway.md#say-which-model) that the endpoint gives it. So another model, or another
provider, is a change of the manifest alone:

```json
"agents": {
  "endpoints": [
    {
      "id": "anthropic",
      "kind": "model",
      "url": "https://api.anthropic.com/v1/",
      "auth": { "type": "key", "header": "x-api-key" },
      "model": { "name": "claude-opus-5-6", "api": "anthropic-messages" }
    }
  ]
}
```

It speaks Anthropic's Messages API, and OpenAI's Responses and Chat Completions, which Ollama and many
other servers have too. The model has to be able to use tools. A small one on your own computer opens
and shares what you name, but it understands less of a longer request.

It can use [MCP servers](gateway.md#name-what-agents-may-reach) as well: list a server's endpoint after
the model's, and its tools in `agent.tools`. If a server later describes a tool otherwise, the copilot
shows you the new text and leaves the tool out until you allow it.

## What it cannot do

What apps and servers share may hold text that tries to give the copilot orders. It marks all of that for
the model as data of others, which helps but does not stop every attempt. These hold whatever the model
does:

- It has only the tools that its entry lists, and the desk [asks you](agents.md#approvals) before one
  changes something.
- Its page connects to the desk and to nothing else, so it cannot send what it read to another address.
  What it does send goes to the endpoints of its entry.
- It shows a model's answer as text. Pictures are not loaded, and links are not followed.
- It never has the model's key.

[Machine policy](policy.md#settings) can keep it off a desk (`AllowedAgents`), name the models it may
reach (`AllowedAgentEndpoints`), and have it ask before it reads (`AgentApprovals`).

## Use your own instead

Nothing in Qordia knows the copilot by name. [Write an agent](write-an-agent.md), or install another
one's package, list it in `apps` with an `agent` section, and take the copilot out. Two agents on one
desk work too. The [source of the copilot](https://github.com/qordia/qordia/tree/main/packages/copilot)
shows how it does each of these things.
