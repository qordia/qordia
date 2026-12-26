---
'@qordia/cli': minor
---

`qordia add agent <name>` writes an agent into the desk: a page with a chat, or with `--template node` a
program with one in the terminal. `--provider` picks its model, one that Ollama runs on this computer,
or one of Anthropic's or OpenAI's. Its tests run on the desk's own rules, without a model. `--client`
makes an MCP client an agent, as before. `qordia remove agent` takes out either, and leaves the code
and the endpoint.
`qordia mcp` adds agents too, new desks have a skill for building them, `qordia-agents`, and
`qordia package` says when an agent's model is on a computer that a desk from a web server cannot reach.
`qordia add` of an app, a module or an extension writes nothing if the desk would not open with it.
See `docs/write-an-agent.md`.
