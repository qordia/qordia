# Build and run a desk

A desk needs only [Node.js](https://nodejs.org) 22.21 or later, or 24.5 or later. You compile
nothing: the CLI installs the signed Qordia runtime from npm, or downloads it, and checks its
signature before it runs it. On Windows, the desk's windows need WebView2, which Windows 11 has.

## Make a desk

```sh
npx create-qordia my-desk
cd my-desk
npm run dev
```

Two apps open, a watchlist and its details. Click an instrument in the watchlist, and the details
show it: the two talk over an FDC3 channel. Change an app's code, and its window reloads.
`--template vue`, `svelte` or `vanilla` makes the apps in another framework.

Then add to it:

```sh
npx qordia add app blotter
npx qordia add module channel-log
npx qordia add extension pricer --node
```

`qordia validate` checks the desk as the runtime would, `npm start` opens it as its users see it,
and `npm run package` writes it for a web server or, with `-- --installer`, an installer. See
[the qordia CLI](cli.md) for every command, and `qordia doctor` if something does not work.

## What a desk holds

| File | What it is for |
|---|---|
| `qordia.json` | The manifest: the desk's apps, where each one lives, and which open together |
| `apps/<id>/` | One web app each, built by `npm run build` into its `dist` |
| `package.json` | The desk's packages, `@qordia/cli` among them, and its scripts |
| `AGENTS.md` and `CLAUDE.md` | The desk's commands and rules, for AI coding tools |
| `.agents/skills/` and `.claude/skills/` | The skills `qordia-desk`, which walks those tools through the common tasks, and `qordia-agents`, for [an AI agent on the desk](write-an-agent.md) |
| `.mcp.json` and `.cursor/mcp.json` | How those tools start `qordia mcp`, which checks the desk and serves these docs |

See [build with an AI coding tool](ai-coding-tools.md) for what the last four do.

Next, read [the desk manifest](manifest.md) for every field, [FDC3 3.0 in Qordia](fdc3.md) to have
your apps talk, and [Save layouts and state](save-state.md) to keep what users do in them.
