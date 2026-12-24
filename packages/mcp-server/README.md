# @qordia/mcp-server

A Qordia desk as an MCP server. An MCP client, such as Claude Desktop, VS Code or Cursor, starts it and
gets the tools that the desk gives one of its agents. The desk asks its user before it lets the client
in, and before each change.

In the folder of a desk, this makes the client an agent of the desk and sets the client up:

```sh
npx qordia add agent claude --client claude --install
```

See [docs/mcp.md](../../docs/mcp.md).
