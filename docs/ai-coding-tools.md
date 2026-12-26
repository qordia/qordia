# Build with an AI coding tool

A desk that `create-qordia` makes is ready for AI coding tools, such as Claude Code, Codex, GitHub
Copilot, Cursor and Gemini CLI. They find its rules, the commands that check it and these docs
without being told where they are, and they check their changes as the runtime would.

## What a new desk holds for them

| File | Read by | What it is |
|---|---|---|
| `AGENTS.md` | Codex, Copilot, Cursor, Gemini CLI and others | The desk's commands, where its parts are, its rules and where the docs are |
| `CLAUDE.md` | Claude Code | One line, `@AGENTS.md`. Claude Code reads `AGENTS.md` by itself only where there is no `CLAUDE.md`, and this way there is one copy of the instructions |
| `.agents/skills/qordia-desk/SKILL.md` | Codex, Gemini CLI, Copilot, Cursor | The skill `qordia-desk`: how to add a part, link two apps, change the manifest, and what to do when stuck |
| `.agents/skills/qordia-agents/SKILL.md` | Codex, Gemini CLI, Copilot, Cursor | The skill `qordia-agents`: how to [build an agent](write-an-agent.md) that works on the desk, from its template to its tests |
| `.claude/skills/` | Claude Code | The same two skills |
| `.mcp.json` | Claude Code, and Copilot in VS Code | Starts [`qordia mcp`](#qordia-mcp) for the desk |
| `.cursor/mcp.json` | Cursor | The same, naming the desk's folder |

Change `AGENTS.md` as the desk grows: it is yours, and nothing writes it again. The skills
follow the [Agent Skills specification](https://agentskills.io/specification), so any tool that reads
skills can use them.

Both MCP files start the desk's own CLI, which `npm install` puts in `node_modules`. This is
`.mcp.json`:

```json
{
  "mcpServers": {
    "qordia": {
      "type": "stdio",
      "command": "node",
      "args": ["node_modules/@qordia/cli/dist/cli.js", "mcp"]
    }
  }
}
```

Claude Code starts it in the desk's folder. Cursor may start it in another, so `.cursor/mcp.json`
names the desk's folder, `${workspaceFolder}`, both before the CLI's path and after `mcp`.

They run `node` and not `npx`, since on Windows `npx` is a batch file, which a program cannot start
without a shell, and since `npx` looks for a package on npm when the desk's is not installed. Each
tool asks you before it first starts a server that a project names.

## qordia mcp

`qordia mcp` serves a desk to an AI coding tool over [MCP](https://modelcontextprotocol.io), on
standard input and output. It answers MCP 2026-07-28 and the older `initialize` handshake that
many tools still use. It works on the desk in the folder it starts in, or in the folder it is given,
as in `qordia mcp path/to/desk`, and refuses a path outside that folder, also through a link. Its docs and schemas are those of its own version, in its npm package, so it needs no
network.

| Tool | What it does |
|---|---|
| `validate` | Checks `qordia.json` and the modules' manifests as the runtime does, or with `policy`, a file of [machine policy](policy.md). It gives `ok`, each problem with its line, fix and docs, and what each setting of a policy does: the same text as `qordia validate`. |
| `schema` | Gives a JSON Schema by its name, such as `platform-manifest.v1` or `module-manifest.v1`. |
| `search_docs` | Searches these docs as the site's search box does, and gives the 8 sections that fit best, each with its title, page, address and text. |
| `read_doc` | Gives the Markdown of the page at a docs address, such as `https://qordia.app/docs/manifest#apps`, which `validate` gives with each problem. |
| `add` | Writes a new app, module, extension or [agent](write-an-agent.md) from the templates, as `qordia add` does, and lists it in `qordia.json`. It never writes over a file and installs nothing: run `npm install` after it. Extensions are in Node.js only. |

`validate`, `schema`, `search_docs` and `read_doc` only read. `add` writes, so a tool asks you
first unless you told it not to.

## The docs, for any AI tool

The site follows [llms.txt](https://llmstxt.org/):
- [`/llms.txt`](https://qordia.app/llms.txt) lists every page, with what it is about, in the order
  of the sidebar, then the decision records and the page for IT.
- Each page has a Markdown copy at its own address with `.md` at the end, such as
  `https://qordia.app/docs/start.md`, and `https://qordia.app/docs/index.md` for `/docs/`. Its links
  are absolute.
- `/llms-full.txt` holds the sidebar's pages in one file.
- Each page's head links its copy (`rel="alternate" type="text/markdown"`) and `/llms.txt`
  (`rel="describedby"`).

## A desk made before these files

`qordia create` writes them only into a new desk. To add them to one you made before:
1. Update its CLI, since older ones have no `qordia mcp`: `npm install -D @qordia/cli@latest`.
2. Make a desk beside it, `npx create-qordia@latest scratch --no-install`, and copy its
   `AGENTS.md`, `CLAUDE.md`, `.mcp.json` and the folders `.agents`, `.claude` and `.cursor` into
   yours. Put your desk's name at the top of `AGENTS.md`.
3. Delete the desk beside it.
