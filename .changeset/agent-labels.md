---
'@qordia/agent': minor
'@qordia/cli': patch
---

`labelled(source, from)` puts what a tool answers in JSON that says whose it is, so that a model takes
orders from it less often. `deskFetch(gateway)`, in `@qordia/agent/ai-sdk`, is `gateway.fetch` for the AI
SDK, which otherwise sends again what the desk refused for now. The agents that `qordia add agent` writes
use both.
