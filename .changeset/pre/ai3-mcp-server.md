---
'@qordia/mcp-server': minor
'@qordia/cli': minor
---

Claude Desktop, VS Code, Cursor and other MCP clients can be agents of a desk. `qordia add agent claude
--client claude --install` adds one to the desk's manifest and sets the client up to start the new
`@qordia/mcp-server`, and `qordia remove agent` undoes both. The apps that `qordia create` and
`qordia add app` write declare the contexts they share, so an agent may read them. See `docs/mcp.md`.
