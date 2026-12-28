---
'@qordia/protocol': minor
'@qordia/platform': minor
'@qordia/testing': minor
'@qordia/cli': minor
'@qordia/runtime-win32-x64': minor
'@qordia/runtime-win32-arm64': minor
'@qordia/runtime-darwin-universal': minor
'@qordia/runtime-linux-x64': minor
---

A model's endpoint in `agents.endpoints` can say which model agents ask for there and which API it has:
`"model": { "name": "claude-opus-5-6", "api": "anthropic-messages" }`. `gateway.endpoints()` gives it to
the agent. `qordia add agent` writes it, and the agents it writes read it, so another model of the same
provider is a change of the manifest and not of code.
