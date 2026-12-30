# @qordia/mcp-server

## 0.1.0

### Minor Changes

- 540c9da: Claude Desktop, VS Code, Cursor and other MCP clients can be agents of a desk. `qordia add agent claude
  --client claude --install` adds one to the desk's manifest and sets the client up to start the new
  `@qordia/mcp-server`, and `qordia remove agent` undoes both. The apps that `qordia create` and
  `qordia add app` write declare the contexts they share, so an agent may read them. See `docs/mcp.md`.

### Patch Changes

- 3fca3e1: The packages have keywords on npm, and link to their pages on qordia.app. The docs have a page on
  micro-frontends, which `qordia mcp` serves too.
- b221b12: `@qordia/mcp-server` is in the MCP Registry, as `io.github.qordia/mcp-server`, so MCP clients that install
  servers from there find it.
- 70eed3f: `@qordia/agent` gives a desk's agent its tools, for whichever agent loop it runs. `deskTools` has the
  desk's own, `mcpClient` those of an MCP server that the manifest lists, and `aiTools`, in
  `@qordia/agent/ai-sdk`, gives both to the AI SDK. When a server changes what it says of a tool,
  `mcpClient` asks the person before a model sees it, and calls the tool only once they said yes.
  `gateway.endpoints()` lists the models and MCP servers that the agent may call. In `@qordia/testing`,
  `scriptedModel` stands in for a model, `mcpClientOf`, in `@qordia/testing/mcp`, is an MCP client of a
  test desk, and `desk.connect` also joins an app of `type` `other`, as its program would. See
  `docs/write-an-agent.md`.
- Updated dependencies [16539ab]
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
  - @qordia/node@0.1.0

## 0.1.0-rc.3

### Minor Changes

- 540c9da: Claude Desktop, VS Code, Cursor and other MCP clients can be agents of a desk. `qordia add agent claude
  --client claude --install` adds one to the desk's manifest and sets the client up to start the new
  `@qordia/mcp-server`, and `qordia remove agent` undoes both. The apps that `qordia create` and
  `qordia add app` write declare the contexts they share, so an agent may read them. See `docs/mcp.md`.

### Patch Changes

- beb596d: `@qordia/agent` gives a desk's agent its tools, for whichever agent loop it runs. `deskTools` has the
  desk's own, `mcpClient` those of an MCP server that the manifest lists, and `aiTools`, in
  `@qordia/agent/ai-sdk`, gives both to the AI SDK. When a server changes what it says of a tool,
  `mcpClient` asks the person before a model sees it, and calls the tool only once they said yes.
  `gateway.endpoints()` lists the models and MCP servers that the agent may call. In `@qordia/testing`,
  `scriptedModel` stands in for a model, `mcpClientOf`, in `@qordia/testing/mcp`, is an MCP client of a
  test desk, and `desk.connect` also joins an app of `type` `other`, as its program would. See
  `docs/write-an-agent.md`.
- Updated dependencies [83d9856]
- Updated dependencies [83d9856]
- Updated dependencies [3f8581a]
- Updated dependencies [540c9da]
- Updated dependencies [ccf8993]
- Updated dependencies [beb596d]
  - @qordia/protocol@0.1.0-rc.2
  - @qordia/node@0.1.0-rc.2
