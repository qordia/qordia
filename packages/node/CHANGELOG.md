# @qordia/node

## 0.1.0

### Minor Changes

- 83d9856: An app can be an agent, which a language model drives: its entry in the manifest gets an `agent`
  section with the tools it may use, and apps mark the intents that agents may use as tools. An agent
  lists and uses its tools with `agent` of `@qordia/platform` and `desk.agent` of `@qordia/node`. It
  gets only the contexts its entry declares, whichever API it calls.
  Each tool says what it takes and what it answers, as JSON Schemas. Each use of one has an audit
  record, with the trace id that the agent gives the call. See `docs/agents.md`.
- 3f8581a: Agents may change things on the desk once its user agrees: open an app, share a context, raise an
  intent, arrange windows, save or open a workspace, and show a notification. The desk asks in a window
  of its own, which no app, module or program can answer, and anything but a yes is a no. A window that
  an agent changed says so, and the tray lists what each agent did and stops it. Machine policy can
  have reads ask too (`AgentApprovals`) and take "Allow until sign-out" away (`AgentStandingGrants`).
  In tests, `createDesk` takes `approve`, which answers as the user would. See `docs/agents.md`.
- 540c9da: A desk asks its user before it lets in an agent that runs outside it, on `@qordia/node` or the bridge,
  and names the program that the agent runs in. `connect` resolves once they agree, and rejects with
  `permission_denied` if they do not. The new `connectAgent` asks nobody until the agent is first used. A
  desk without windows still lets agents in, where they can only read.
  
  `agent.call` takes a `signal`, which gives up on a call, and on asking the user about it.
- ccf8993: An agent asks models, and MCP servers outside the desk, through the desk: `gateway.fetch` of
  `@qordia/platform`, and `desk.gateway` of `@qordia/node`, is a `fetch` to give to a provider's SDK.
  The manifest's `agents.endpoints` names what agents may reach, and the desk signs in there with a key
  or a token that no page or program gets. The user approves the tools of a server as they do the desk's
  own, and each call has an audit record, with the tokens that a model used. `qordia key set` and
  `qordia key remove` keep the keys, and `createDesk` of `@qordia/testing` takes `endpoints`, which answers
  for the servers. Machine policy narrows what desks may name with `AllowedAgentEndpoints`. See
  `docs/gateway.md`.
- 70eed3f: `@qordia/agent` gives a desk's agent its tools, for whichever agent loop it runs. `deskTools` has the
  desk's own, `mcpClient` those of an MCP server that the manifest lists, and `aiTools`, in
  `@qordia/agent/ai-sdk`, gives both to the AI SDK. When a server changes what it says of a tool,
  `mcpClient` asks the person before a model sees it, and calls the tool only once they said yes.
  `gateway.endpoints()` lists the models and MCP servers that the agent may call. In `@qordia/testing`,
  `scriptedModel` stands in for a model, `mcpClientOf`, in `@qordia/testing/mcp`, is an MCP client of a
  test desk, and `desk.connect` also joins an app of `type` `other`, as its program would. See
  `docs/write-an-agent.md`.
- f622510: `@qordia/node`, a Node.js program's place on a running desk: `connect({ appId })` finds the desk and
  joins it as one of its apps of `type` `other`, and gives the program standard FDC3 3.0, the desk's
  state and the user's tokens, with the platform SDK's `QordiaError`. It joins the desk again after a
  drop, with its channels and listeners. See `docs/node.md`.
  
  `QordiaMessaging.resubscribe()` subscribes the FDC3 proxy's listeners again over a new connection
  to the desktop agent, and `EXCHANGE_TIMEOUT_MS` is how long a request waits for its answer.

### Patch Changes

- 3fca3e1: The packages have keywords on npm, and link to their pages on qordia.app. The docs have a page on
  micro-frontends, which `qordia mcp` serves too.
- Updated dependencies [16539ab]
- Updated dependencies [7c4f5b8]
- Updated dependencies [63f70b0]
- Updated dependencies [3fca3e1]
- Updated dependencies [022a552]
- Updated dependencies [b260c5b]
- Updated dependencies [022a552]
- Updated dependencies [022a552]
- Updated dependencies [b260c5b]
- Updated dependencies [b260c5b]
- Updated dependencies [6265f9f]
- Updated dependencies [2676b7c]
- Updated dependencies [63f70b0]
- Updated dependencies [f972fe4]
- Updated dependencies [b260c5b]
- Updated dependencies [83d9856]
- Updated dependencies [83d9856]
- Updated dependencies [3f8581a]
- Updated dependencies [540c9da]
- Updated dependencies [ccf8993]
- Updated dependencies [70eed3f]
- Updated dependencies [c1b6d6c]
- Updated dependencies [ea2e01d]
- Updated dependencies [ea2e01d]
- Updated dependencies [ea2e01d]
- Updated dependencies [55840fa]
- Updated dependencies [55840fa]
- Updated dependencies [8866f99]
- Updated dependencies [1538de0]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [e413f06]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [ce2b89d]
- Updated dependencies [2ee7bdb]
- Updated dependencies [e6a1574]
- Updated dependencies [1b11dcb]
- Updated dependencies [1b11dcb]
- Updated dependencies [8ffb62a]
- Updated dependencies [454016f]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [1eb223a]
- Updated dependencies [7dabeb5]
- Updated dependencies [7dabeb5]
- Updated dependencies [7dabeb5]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
  - @qordia/protocol@0.1.0
  - @qordia/platform@0.1.0
  - @qordia/sdk-fdc3@0.1.0

## 0.1.0-rc.2

### Minor Changes

- 83d9856: An app can be an agent, which a language model drives: its entry in the manifest gets an `agent`
  section with the tools it may use, and apps mark the intents that agents may use as tools. An agent
  lists and uses its tools with `agent` of `@qordia/platform` and `desk.agent` of `@qordia/node`. It
  gets only the contexts its entry declares, whichever API it calls.
  Each tool says what it takes and what it answers, as JSON Schemas. Each use of one has an audit
  record, with the trace id that the agent gives the call. See `docs/agents.md`.
- 3f8581a: Agents may change things on the desk once its user agrees: open an app, share a context, raise an
  intent, arrange windows, save or open a workspace, and show a notification. The desk asks in a window
  of its own, which no app, module or program can answer, and anything but a yes is a no. A window that
  an agent changed says so, and the tray lists what each agent did and stops it. Machine policy can
  have reads ask too (`AgentApprovals`) and take "Allow until sign-out" away (`AgentStandingGrants`).
  In tests, `createDesk` takes `approve`, which answers as the user would. See `docs/agents.md`.
- 540c9da: A desk asks its user before it lets in an agent that runs outside it, on `@qordia/node` or the bridge,
  and names the program that the agent runs in. `connect` resolves once they agree, and rejects with
  `permission_denied` if they do not. The new `connectAgent` asks nobody until the agent is first used. A
  desk without windows still lets agents in, where they can only read.
  
  `agent.call` takes a `signal`, which gives up on a call, and on asking the user about it.
- ccf8993: An agent asks models, and MCP servers outside the desk, through the desk: `gateway.fetch` of
  `@qordia/platform`, and `desk.gateway` of `@qordia/node`, is a `fetch` to give to a provider's SDK.
  The manifest's `agents.endpoints` names what agents may reach, and the desk signs in there with a key
  or a token that no page or program gets. The user approves the tools of a server as they do the desk's
  own, and each call has an audit record, with the tokens that a model used. `qordia key set` and
  `qordia key remove` keep the keys, and `createDesk` of `@qordia/testing` takes `endpoints`, which answers
  for the servers. Machine policy narrows what desks may name with `AllowedAgentEndpoints`. See
  `docs/gateway.md`.
- beb596d: `@qordia/agent` gives a desk's agent its tools, for whichever agent loop it runs. `deskTools` has the
  desk's own, `mcpClient` those of an MCP server that the manifest lists, and `aiTools`, in
  `@qordia/agent/ai-sdk`, gives both to the AI SDK. When a server changes what it says of a tool,
  `mcpClient` asks the person before a model sees it, and calls the tool only once they said yes.
  `gateway.endpoints()` lists the models and MCP servers that the agent may call. In `@qordia/testing`,
  `scriptedModel` stands in for a model, `mcpClientOf`, in `@qordia/testing/mcp`, is an MCP client of a
  test desk, and `desk.connect` also joins an app of `type` `other`, as its program would. See
  `docs/write-an-agent.md`.

### Patch Changes

- Updated dependencies [83d9856]
- Updated dependencies [83d9856]
- Updated dependencies [3f8581a]
- Updated dependencies [540c9da]
- Updated dependencies [ccf8993]
- Updated dependencies [beb596d]
  - @qordia/protocol@0.1.0-rc.2
  - @qordia/platform@0.1.0-rc.2
  - @qordia/sdk-fdc3@0.1.0-rc.2

## 0.1.0-rc.1

### Patch Changes

- Updated dependencies [e413f06]
  - @qordia/protocol@0.1.0-rc.1
  - @qordia/platform@0.1.0-rc.1
  - @qordia/sdk-fdc3@0.1.0-rc.1

## 0.1.0-rc.0

### Minor Changes

- f622510: `@qordia/node`, a Node.js program's place on a running desk: `connect({ appId })` finds the desk and
  joins it as one of its apps of `type` `other`, and gives the program standard FDC3 3.0, the desk's
  state and the user's tokens, with the platform SDK's `QordiaError`. It joins the desk again after a
  drop, with its channels and listeners. See `docs/node.md`.
  
  `QordiaMessaging.resubscribe()` subscribes the FDC3 proxy's listeners again over a new connection
  to the desktop agent, and `EXCHANGE_TIMEOUT_MS` is how long a request waits for its answer.

### Patch Changes

- Updated dependencies [c1b6d6c]
- Updated dependencies [ea2e01d]
- Updated dependencies [ea2e01d]
- Updated dependencies [ea2e01d]
- Updated dependencies [55840fa]
- Updated dependencies [55840fa]
- Updated dependencies [8866f99]
- Updated dependencies [1538de0]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [ce2b89d]
- Updated dependencies [2ee7bdb]
- Updated dependencies [e6a1574]
- Updated dependencies [1b11dcb]
- Updated dependencies [1b11dcb]
- Updated dependencies [8ffb62a]
- Updated dependencies [454016f]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [1eb223a]
- Updated dependencies [7dabeb5]
- Updated dependencies [7dabeb5]
- Updated dependencies [7dabeb5]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
  - @qordia/sdk-fdc3@0.1.0-rc.0
  - @qordia/platform@0.1.0-rc.0
  - @qordia/protocol@0.1.0-rc.0
