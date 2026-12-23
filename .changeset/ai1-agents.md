---
'@qordia/protocol': minor
'@qordia/platform': minor
'@qordia/node': minor
'@qordia/testing': minor
'@qordia/cli': minor
---

An app can be an agent, which a language model drives: its entry in the manifest gets an `agent`
section with the tools it may use, and apps mark the intents that agents may use as tools. An agent
lists and uses its tools with `agent` of `@qordia/platform` and `desk.agent` of `@qordia/node`. It
gets only the contexts its entry declares, and for now only tools that read, whichever API it calls.
Each use of a tool has an audit record. See `docs/agents.md`.
