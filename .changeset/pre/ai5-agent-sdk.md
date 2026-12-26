---
'@qordia/agent': minor
'@qordia/protocol': minor
'@qordia/platform': minor
'@qordia/node': minor
'@qordia/testing': minor
'@qordia/mcp-server': patch
---

`@qordia/agent` gives a desk's agent its tools, for whichever agent loop it runs. `deskTools` has the
desk's own, `mcpClient` those of an MCP server that the manifest lists, and `aiTools`, in
`@qordia/agent/ai-sdk`, gives both to the AI SDK. When a server changes what it says of a tool,
`mcpClient` asks the person before a model sees it, and calls the tool only once they said yes.
`gateway.endpoints()` lists the models and MCP servers that the agent may call. In `@qordia/testing`,
`scriptedModel` stands in for a model, `mcpClientOf`, in `@qordia/testing/mcp`, is an MCP client of a
test desk, and `desk.connect` also joins an app of `type` `other`, as its program would. See
`docs/write-an-agent.md`.
