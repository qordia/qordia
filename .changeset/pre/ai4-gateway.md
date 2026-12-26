---
'@qordia/protocol': minor
'@qordia/platform': minor
'@qordia/node': minor
'@qordia/testing': minor
'@qordia/cli': minor
---

An agent asks models, and MCP servers outside the desk, through the desk: `gateway.fetch` of
`@qordia/platform`, and `desk.gateway` of `@qordia/node`, is a `fetch` to give to a provider's SDK.
The manifest's `agents.endpoints` names what agents may reach, and the desk signs in there with a key
or a token that no page or program gets. The user approves the tools of a server as they do the desk's
own, and each call has an audit record, with the tokens that a model used. `qordia key set` and
`qordia key remove` keep the keys, and `createDesk` of `@qordia/testing` takes `endpoints`, which answers
for the servers. Machine policy narrows what desks may name with `AllowedAgentEndpoints`. See
`docs/gateway.md`.
