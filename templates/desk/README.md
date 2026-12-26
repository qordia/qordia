# {{title}}

A Qordia desk: two web apps, linked over FDC3. Pick an instrument in one, and the other shows it.

- `npm run dev` opens the desk, with each app on a dev server that reloads it as you change it.
- `npm start` builds the apps, and opens the desk as its users see it.
- `npm run package -- --url https://desks.example/my-desk/` builds the apps and writes the desk
  into `dist/web`, to publish at that URL, with the link and the shortcuts that open it there.

`qordia.json` is the desk's manifest. Each app is a folder of `apps/`.
`npx qordia add extension <name> --node` adds a program the desk starts, `npx qordia add agent <name>`
an agent that a language model drives, and `npx qordia --help` lists the rest. See https://qordia.app/docs/cli.

The desk remembers its windows. https://qordia.app/docs/save-state has the code that keeps what your
apps show, and https://qordia.app/docs/run-a-server sets up a server that takes both to a user's other
computers.

For AI coding tools: `AGENTS.md` holds the desk's commands and rules, and `CLAUDE.md` points Claude
Code to it. The skills in `.agents/skills` and `.claude/skills` walk through the common tasks:
`qordia-desk` through a desk's, and `qordia-agents` through an agent's. `.mcp.json` and `.cursor/mcp.json` start `qordia mcp`, which checks the desk and
serves the docs of its version. See https://qordia.app/docs/ai-coding-tools.
