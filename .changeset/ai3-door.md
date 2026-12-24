---
'@qordia/node': minor
'@qordia/platform': minor
'@qordia/protocol': minor
'@qordia/testing': minor
'@qordia/cli': minor
---

A desk asks its user before it lets in an agent that runs outside it, on `@qordia/node` or the bridge,
and names the program that the agent runs in. `connect` resolves once they agree, and rejects with
`permission_denied` if they do not. The new `connectAgent` asks nobody until the agent is first used. A
desk without windows still lets agents in, where they can only read.

`agent.call` takes a `signal`, which gives up on a call, and on asking the user about it.
