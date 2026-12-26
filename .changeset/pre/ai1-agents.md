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
gets only the contexts its entry declares, whichever API it calls.
Each tool says what it takes and what it answers, as JSON Schemas. Each use of one has an audit
record, with the trace id that the agent gives the call. See `docs/agents.md`.
