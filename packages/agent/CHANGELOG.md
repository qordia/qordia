# @qordia/agent

## 0.1.0-rc.0

### Minor Changes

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
