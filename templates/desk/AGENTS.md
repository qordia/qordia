# {{title}}

This folder is a Qordia desk: `qordia.json`, its manifest, and the web apps, modules and
extensions it names. Qordia runs each app in a window of its own and links them over FDC3 3.0.
Nothing here is compiled; Node.js and npm are all it needs.

## Commands
- `npm run dev` opens the desk, each app on a dev server that reloads it.
- `npx qordia validate` checks `qordia.json` and the modules' manifests as the runtime does. Run it
  after every change to a manifest: each problem names its line, its fix and its docs.
- `npx qordia add app <id> --template react|vue|svelte|vanilla`, `add agent <name>`,
  `add module <name>` and `add extension <name> --node` write a new part from Qordia's templates and
  list it in the manifest. Use them rather than writing a part by hand.
- `npm run build` builds every app; `npx qordia --help` lists the other commands.

## Where things are
- `qordia.json`: the manifest. Its schema is the URL in its `$schema`.
- `apps/<id>/`: one web app or agent each, listed in the manifest's `apps`.
- `modules/<name>/` and `extensions/<name>/`: each with its `qordia-module.json`.

## Rules
- Apps share data only over FDC3 3.0, through `getAgent()` from `@finos/fdc3`. Use 3.0's API, and
  the standard context types, such as `fdc3.instrument`, where one fits.
- Qordia's own extras are in `@qordia/platform`. Nothing else talks to the runtime.
- Give an app only the `permissions` it needs: the runtime refuses the rest.
- No secrets, tokens or tenant ids in `qordia.json` or in an app. Sign-in is the desk's `auth`.

## Docs
- https://qordia.app/llms.txt lists every page, as Markdown.
- `npx qordia mcp` serves the checks, the schemas and a search of the docs of this version.
- The `qordia-desk` skill walks through the common tasks, and `qordia-agents` through those of an
  agent, which a language model drives.
