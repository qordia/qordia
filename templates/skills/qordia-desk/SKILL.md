---
name: qordia-desk
description: "Build, change and check a Qordia desk: its qordia.json manifest, its web apps linked over FDC3 3.0, its modules and extensions. Use in a folder with a qordia.json, or when asked to add an app, link two apps or fix a manifest problem."
license: MIT OR Apache-2.0
---

# Work on a Qordia desk

A desk is a folder with `qordia.json`, its manifest, and the parts it names: web apps in `apps/`,
modules in `modules/` and extensions in `extensions/`. Run every command in the desk's folder.

## Add a part

1. Write it from Qordia's template, which also lists it in `qordia.json`:
   - an app: `npx qordia add app <id> --template react|vue|svelte|vanilla`
   - a program on the computer, such as Excel: `npx qordia add app <id> --native <path>`
   - a module, code the desk runs in a window of its own: `npx qordia add module <name>`
   - an extension, a program the desk starts: `npx qordia add extension <name> --node`
   - an agent, which a language model drives: `npx qordia add agent <name>`, with the `qordia-agents`
     skill
2. `npx qordia validate`, and fix every problem it names before going on.
3. `npm run dev` opens the desk. Each app's window reloads as its code changes.

Do not write a part by hand: the templates set up its build, its manifest entry and its link.

## Link two apps

Apps share data over FDC3 3.0 only, through `getAgent()` from `@finos/fdc3`.

To share what the user picked, both apps join a user channel. One broadcasts, and the other
listens:

```js
import { getAgent } from '@finos/fdc3';

const fdc3 = await getAgent();
const [channel] = await fdc3.getUserChannels();
if (channel !== undefined) await fdc3.joinUserChannel(channel.id);

// In the app the user picks in:
await fdc3.broadcast({ type: 'fdc3.instrument', id: { ticker: 'MSFT' } });

// In the app that shows it:
await fdc3.addContextListener('fdc3.instrument', (instrument) => show(instrument.id.ticker));
```

To ask another app to do something, use an intent. The app that does it declares the intent in
its entry of `qordia.json`, and handles it:

```json
"interop": { "intents": { "listensFor": { "ViewChart": { "contexts": ["fdc3.instrument"] } } } }
```

```js
await fdc3.addIntentListener('ViewChart', (instrument) => drawChart(instrument.id.ticker));
```

Any other app raises it:

```js
await fdc3.raiseIntent('ViewChart', { type: 'fdc3.instrument', id: { ticker: 'MSFT' } });
```

Use a standard context type, such as `fdc3.instrument`, `fdc3.contact` or `fdc3.order`, where one
fits. Use FDC3 3.0's API: 3.0 removed `joinChannel` and `getSystemChannels`.

## Keep state and layouts

The desk saves its windows by itself. An app saves the rest with `@qordia/platform`:

```js
import { app, state } from '@qordia/platform';

// What this window shows, kept with the layout.
const saved = await app.getSavedState();
await app.onSaveState(() => ({ customer: currentCustomer() }));

// What the app keeps for the user, in every window.
await state.subscribe('columns', (columns) => showColumns(columns ?? ['name']));
// Call this when the user picks others, not as the page loads.
const pickColumns = (columns) => state.set('columns', columns);
```

Do not use `localStorage` for what should follow the user to another computer. That takes a storage
service, in the manifest's `state.remote`, and sign-in: read `/docs/run-a-server`.

## Change the manifest

- Write only what its schema allows: the URL in its `$schema`, or the `schema` tool of
  `qordia mcp` with the name `platform-manifest.v1`.
- Give each app only the `permissions` it uses. The runtime refuses everything else.
- Never put a secret, token, password or tenant id in `qordia.json` or in an app. Sign-in is the
  manifest's `auth`, and the runtime holds the tokens.
- Run `npx qordia validate` after each change. Each problem gives its line, its fix and a link to
  its docs.

## When stuck

- Search the docs of this desk's version with the `search_docs` tool of `qordia mcp`, and read a
  page with `read_doc`. Without it, https://qordia.app/llms.txt lists every page as Markdown.
- `npx qordia doctor` checks what the desk needs on this computer, and says the fix of what fails.
- `npx qordia <command> --help` says how each command is used.
