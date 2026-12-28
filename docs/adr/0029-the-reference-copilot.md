# 0029: The reference copilot

- Status: accepted
- Date: 2026-12-28
- Milestone: AI6
- Changes: ADR 0027 in two things. A model endpoint can name its model and API, and `@qordia/agent`
  has two helpers that an agent of any kind may use

## Context

A desk's agents have tools, approvals, credentials and tests since AI5, but nobody can open one without
writing it first. AI6 adds an assistant that a desk installs, and that a firm can replace. It has to run
unchanged on whichever model the desk has, and it reads text that anybody may have written: contexts of
other apps, and the answers of outside servers.

## Decision

- **`@qordia/copilot` is an agent app, from public packages alone.** It is a page in an npm package, which
  `qordia add copilot` installs and lists in the manifest like any other app. The runtime does not know
  it, so another agent app can take its place.
- **An endpoint can name its model.** An endpoint of kind `model` takes an optional
  `"model": { "name", "api" }`, where `api` is `anthropic-messages`, `openai-responses` or
  `openai-chat-completions`. `gateway.endpoints()` gives it to the agent, so a change of model is a change
  of the manifest. The names are those of the APIs and not of their makers, as many servers speak
  another's, Ollama for one.
  - It says what to ask for and limits nothing: the gateway does not read requests (ADR 0026). A limit
    belongs on the key, or on the firm's own proxy.
  - One model an endpoint, and no picker in the copilot, which uses the first model endpoint of its
    entry. The desk chooses.
- **The loop is the AI SDK's `ToolLoopAgent`.** A spike ran one loop against all three APIs. It found two
  faults, which we work around:
  - It sends a request again after any 429, also when the response says not to. So `deskFetch` in
    `@qordia/agent/ai-sdk` rejects with what the desk refused, and the SDK gives up at once.
  - It ends in silence at its limit of steps. The copilot stops after 12 and says so.
- **What was sent stays as it was.** The instructions and the list of tools are the same for a whole chat.
  What changes, the desk's apps and the channel's context, comes after the user's question, as the answer
  of a tool the copilot used itself, and only when it differs from the last one. Where the user turns the
  context off, `get_context` stays in the list and answers that. So prompt caches keep working, and so
  does the thinking that Claude ties to the text before it.
- **Text of others is marked.** `labelled(source, from)` in `@qordia/agent` puts the text of a tool
  source's answers in JSON that says whose it is, and the instructions say that only the user's own
  messages give orders. An agent opts in: the shape of an answer matters to those that read it.
- **Marking is a help and not the boundary.** Studies of marking report far fewer successful attacks, and
  others report attacks that adapt to it. What holds is the desk's: approvals, policy, the permissions of
  the copilot's entry, and a page that can send nothing out. Its content security policy lets it connect
  to the desk alone, and it draws a model's Markdown as text, with no HTML, no image and no link to follow.
- **Chats are the app's normal state**, at most 20 of them, one key each. They follow the user, and are
  stored wherever the desk stores state, a state service included.

## Consequences

- An agent whose endpoint names no model, such as one written before this, works as it did. The copilot
  shows what to add to the manifest.
- A chat holds what the user's apps shared while it went on. A desk that wants none of that kept can
  keep its state in memory, by the policy it has for that.
- A saved chat leaves out the model's thinking and cuts long answers of tools, so that it fits in one
  value of state.
- The page's policy names the address of Tauri's IPC, which a change of Tauri could move. A test on the
  real runtime asks the desk something, and tries to reach an address outside.
