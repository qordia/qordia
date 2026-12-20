---
'@qordia/cli': minor
---

`qordia mcp` serves the desk in its folder to an AI coding tool over MCP, on standard input and
output. Its tools are `validate`, the same check and text as `qordia validate`; `schema`;
`search_docs` and `read_doc`, over the docs of the CLI's own version, which its package now holds
with the schemas; and `add`, as `qordia add` does, installing nothing. It works only in the desk's
folder, the one it starts in or the one it is given.

`qordia create` also writes what AI coding tools read: `AGENTS.md`, `CLAUDE.md`, the skill
`qordia-desk` in `.agents/skills` and `.claude/skills`, and `.mcp.json` and `.cursor/mcp.json`,
which start `qordia mcp`. See https://qordia.app/docs/ai-coding-tools.
