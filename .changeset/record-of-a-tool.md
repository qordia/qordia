---
'@qordia/runtime-win32-x64': patch
'@qordia/runtime-win32-arm64': patch
'@qordia/runtime-darwin-universal': patch
'@qordia/runtime-linux-x64': patch
---

The audit record of an agent's call to a tool of an outside MCP server no longer says that the call
failed if the server had answered it, as when the agent closed its MCP client as soon as it had the
answer.
