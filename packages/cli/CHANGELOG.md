# @qordia/cli

## 0.1.0-rc.3

### Minor Changes

- 83d9856: Machine policy has two more settings: `AgentsEnabled` keeps every agent off the desks of a
  computer, and `AllowedAgents` lists the apps that may be one.
- 83d9856: An app can be an agent, which a language model drives: its entry in the manifest gets an `agent`
  section with the tools it may use, and apps mark the intents that agents may use as tools. An agent
  lists and uses its tools with `agent` of `@qordia/platform` and `desk.agent` of `@qordia/node`. It
  gets only the contexts its entry declares, whichever API it calls.
  Each tool says what it takes and what it answers, as JSON Schemas. Each use of one has an audit
  record, with the trace id that the agent gives the call. See `docs/agents.md`.
- 3f8581a: Agents may change things on the desk once its user agrees: open an app, share a context, raise an
  intent, arrange windows, save or open a workspace, and show a notification. The desk asks in a window
  of its own, which no app, module or program can answer, and anything but a yes is a no. A window that
  an agent changed says so, and the tray lists what each agent did and stops it. Machine policy can
  have reads ask too (`AgentApprovals`) and take "Allow until sign-out" away (`AgentStandingGrants`).
  In tests, `createDesk` takes `approve`, which answers as the user would. See `docs/agents.md`.
- 540c9da: A desk asks its user before it lets in an agent that runs outside it, on `@qordia/node` or the bridge,
  and names the program that the agent runs in. `connect` resolves once they agree, and rejects with
  `permission_denied` if they do not. The new `connectAgent` asks nobody until the agent is first used. A
  desk without windows still lets agents in, where they can only read.
  
  `agent.call` takes a `signal`, which gives up on a call, and on asking the user about it.
- 540c9da: Claude Desktop, VS Code, Cursor and other MCP clients can be agents of a desk. `qordia add agent claude
  --client claude --install` adds one to the desk's manifest and sets the client up to start the new
  `@qordia/mcp-server`, and `qordia remove agent` undoes both. The apps that `qordia create` and
  `qordia add app` write declare the contexts they share, so an agent may read them. See `docs/mcp.md`.
- ccf8993: An agent asks models, and MCP servers outside the desk, through the desk: `gateway.fetch` of
  `@qordia/platform`, and `desk.gateway` of `@qordia/node`, is a `fetch` to give to a provider's SDK.
  The manifest's `agents.endpoints` names what agents may reach, and the desk signs in there with a key
  or a token that no page or program gets. The user approves the tools of a server as they do the desk's
  own, and each call has an audit record, with the tokens that a model used. `qordia key set` and
  `qordia key remove` keep the keys, and `createDesk` of `@qordia/testing` takes `endpoints`, which answers
  for the servers. Machine policy narrows what desks may name with `AllowedAgentEndpoints`. See
  `docs/gateway.md`.
- 316af6f: `qordia add agent <name>` writes an agent into the desk: a page with a chat, or with `--template node` a
  program with one in the terminal. `--provider` picks its model, one that Ollama runs on this computer,
  or one of Anthropic's or OpenAI's. Its tests run on the desk's own rules, without a model. `--client`
  makes an MCP client an agent, as before. `qordia remove agent` takes out either, and leaves the code
  and the endpoint.
  `qordia mcp` adds agents too, new desks have a skill for building them, `qordia-agents`, and
  `qordia package` says when an agent's model is on a computer that a desk from a web server cannot reach.
  `qordia add` of an app, a module or an extension writes nothing if the desk would not open with it.
  See `docs/write-an-agent.md`.
- 5bdc3e3: The launcher saves the desk's windows as a workspace, under a name the user types, and deletes the
  user's own. Its setting `searchWorkspaces` turns this off too. With no window open, saving a workspace
  now fails with `conflict`, where it stored one that closed every window once opened.

### Patch Changes

- 30eeedb: `qordia theme validate`, `qordia theme preview` and `qordia add theme` work with npm 12, which
  prints the JSON of `npm pack` and `npm view` in another shape.
- 95cf0f2: `npx create-qordia` and `npm install` in a new desk no longer warn of deprecated packages, of
  vulnerabilities in the packages `qordia verify` uses, or, on Windows, of how the CLI starts npm. The
  CLI's downloads no longer wait without end for a proxy that never answers. `qordia verify` needs
  Node.js 22.21 or later, or 24.5 or later, with `--bundle` too.
- 296192d: Each package has a README, and the docs that `qordia mcp` serves have two new guides: saving layouts
  and state, and running your own server. The skill in new desks says how an app keeps state.
- Updated dependencies [3f8581a]
  - @qordia/theme@0.1.0-rc.2

## 0.1.0-rc.2

### Patch Changes

- 0.1.0-rc.1 reached npm only as the runtime's packages, `@qordia/runtime-*`. Its CLI,
  `create-qordia` and libraries come to npm with this release, the first that the release key in AWS
  KMS signs (see `docs/security/releases.md`).

## 0.1.0-rc.1

### Minor Changes

- f3267d1: `qordia mcp` serves the desk in its folder to an AI coding tool over MCP, on standard input and
  output. Its tools are `validate`, the same check and text as `qordia validate`; `schema`;
  `search_docs` and `read_doc`, over the docs of the CLI's own version, which its package now holds
  with the schemas; and `add`, as `qordia add` does, installing nothing. It works only in the desk's
  folder, the one it starts in or the one it is given.
  
  `qordia create` also writes what AI coding tools read: `AGENTS.md`, `CLAUDE.md`, the skill
  `qordia-desk` in `.agents/skills` and `.claude/skills`, and `.mcp.json` and `.cursor/mcp.json`,
  which start `qordia mcp`. See https://qordia.app/docs/ai-coding-tools.
- e413f06: A key in `runtime-keys.json` may be retired with `qordia.signed`, the versions it signed: the CLI,
  the launcher and the runtime trust it for those versions alone, so the release key can change (see
  `docs/security/releases.md`). A key set that lists a key twice is refused. The library's
  `signRuntime` takes a `Signer` in place of a private key, as `keySigner(key)` and `pemSigner(pem)`
  give, so a key service that never gives out its key can sign a release.
- e413f06: Machine policy has two new settings: `UpdateRing` (`pilot` or `broad`), whether a computer takes
  each version of Qordia as soon as it is released or once it has been out for a week, and
  `UpdateMirrorUrl`, a folder of the computer's own that the launcher and the runtime fetch versions
  and channels from in place of qordia.app and GitHub. The heartbeat names the channel and the ring
  each installation updates in, and the admin service's fleet counts installations by them.
  `@qordia/protocol`'s `Policy` and `FleetGroup` types have them, and `qordia validate` checks the
  settings. See `docs/deploy.md`.
- e413f06: `qordia verify <files...>` checks that Qordia's Release workflow built each file, such as an MSI or
  one of Qordia's npm packages, on GitHub's runners, as its provenance attestation, signed through
  Sigstore, says, and lists the SBOMs that describe it. It asks GitHub for the attestations, with the
  token in `GH_TOKEN` or `GITHUB_TOKEN` if one is set, or reads them from a release's
  `attestations.jsonl` with `--bundle`; `--source-ref` names the tag they must be built from.

### Patch Changes

- e413f06: `qordia doctor` says when WebView2 is older than the runtime's minimum, 120.0.2210.55, which the
  runtime now checks as it starts.
- @qordia/theme@0.1.0-rc.1

## 0.1.0-rc.0

### Minor Changes

- c1b6d6c: `window.fdc3` is FDC3 3.0. "Coming from FDC3 2.x" in docs/fdc3.md lists what that removes, changes and
  adds.
  
  In `@qordia/react`, `useFdc3Context` now returns `{ context, metadata }`, and `useClearContext` is new.
  
  An app in the desk manifest may have an `fdc3Version`.
  
  Every package needs Node.js 22 or later.
- 55840fa: Add `qordia manifest keygen <key.pem>`, which writes a new P-256 signing key and prints the public
  key line for the `ManifestSigningKeys` policy, and
  `qordia manifest sign --key <key.pem> --for <url> <qordia.json>`, which writes `qordia.json.jws`,
  the signature of a desk for the place it loads from. Both need only Node.js.
- 1538de0: Add `qordia audit verify [<file or folder>...]`, which checks that no line of the runtime's audit
  files was changed, removed, added or moved, and exits with 1 if one was. With no argument it
  checks this computer's audit folder. It needs only Node.js.
- ebcd87a: Add `qordia add theme <package> [--manifest <qordia.json>]`. It checks the one version of a theme
  npm's registry lists, as `qordia theme validate` checks a folder, with what the registry says of it,
  and if the runtime would load it, installs that version where npm keeps the desk's packages, with no
  install script run, and names it as the desk's theme. `@qordia/theme/engine` adds
  `validateTarball()`, which checks a theme's `.tgz` against its integrity, and `checkPackageJson()`.
  A theme or a string package may no longer list dependencies in its `package.json`, nor hold an
  `npm-shrinkwrap.json` or a `node_modules` folder, and a pinned package's `.tgz` may no longer hold
  one path twice or anything after the end of its archive: the runtime and `qordia theme validate`
  refuse them.
- ebcd87a: Add `qordia theme new <folder>`, which writes Qordia's default theme into a new or empty folder to
  start a theme from, with the id and the name of the folder's name. `@qordia/theme/engine` adds
  `defaultThemeFiles()`: the default theme's files, as the runtime has them.
- ebcd87a: Add `qordia theme preview [<folder>] [--port <port>] [--no-open]`. It checks a theme as
  `qordia theme validate` does, then serves on this computer a gallery of Qordia's own modules in it,
  in light, dark and high contrast, and opens it in the browser. `@qordia/theme/engine` adds
  `resolveFolder()`, which resolves the theme in a folder for a mode, and each resolved theme now
  gives its tokens' `variables`, each CSS value by its custom property.
- ebcd87a: Add `qordia theme validate [<folder>]`, which checks a theme package as the runtime does (no code,
  tokens that resolve and fill the theme contract in each mode) and also fails text below WCAG 2.2 AA
  contrast, exiting with 1. A folder with a `package.json` is checked as npm would install it.
  `@qordia/theme/engine` adds `validateFolder(path, files?)`, which checks a theme's folder, or only
  the files named of it, reading it as the runtime does: it lists every file and reads only those the
  check needs.
- 534e734: The runtime encrypts the file where a desk keeps its layouts and state on the user's computer, with a
  key that the system's credential store holds. A file from before is encrypted as the desk starts. See
  `docs/data-protection.md`.
- 534e734: The runtime's own copy of a Qordia module now comes before a package of the same name in a
  `node_modules` folder above the desk, which another user of the computer may have put there. A desk
  started with `--dev` takes the one in `node_modules` first, as before.
- e4c2b08: Qordia's modules meet WCAG 2.2 AA as far as axe and the keyboard show. The dock shows each channel's number
  in its colour, on buttons big enough to press, and its command gives it the keyboard. The launcher says how
  many results there are, and notifications are announced to screen readers. The keyboard focus and the picked
  tab show in contrast themes, and the notification history's header no longer covers what has the keyboard.
  `adoptKit` draws a ring around whatever has the focus, and a module's page has the module's title. Windows
  with a title bar zoom with Ctrl and the mouse wheel, + or -, on Windows. An app with `theme.inject` `off` no
  longer starts in the desk's colour scheme for a moment. See `docs/accessibility.md`.
- e4c2b08: With `metrics` or `full` telemetry, a desk on Windows sends the memory and the processor time of each
  app's own pages, as `qordia.app.memory` and `qordia.app.cpu`.
- e4c2b08: A desk with a state service syncs once more before it quits or signs the user out, for at most 3 seconds,
  and when the user logs off from Windows, for at most 2. So what they changed last is there on their next
  computer, and a desk with `state.local.mode` `memory` no longer loses it. The desk's windows are also
  saved at log-off.
- e4c2b08: On macOS, the desk follows the system's accent colour and "Reduce motion", and shows high contrast
  with "Increase contrast", in the theme's own colours.
- e4c2b08: A signed desk opens while its server is down. The runtime keeps the last manifest of each desk whose
  signature machine policy checks, and opens the desk from it, checked again, when the server cannot be
  reached or answers with an error of its own. The user is told, and the audit event `manifest.loaded`
  says when the server last gave the manifest. `OfflineGraceMinutes` now also limits how old that may be,
  and `0` turns it off. A team file that the manifest pins opens from a copy too. See `docs/resilience.md`.
- e4c2b08: A page that crashes loads again in its window, on its user channel and with the state it saved, up to
  three times in ten minutes. So does every page once WebView2's browser process ends. On Windows the
  desk asks the user about an app that hangs. The audit event `page.failed` records each failure. See
  `docs/resilience.md`.
- e4c2b08: On Windows, the runtime starts again by itself after it crashes or stops responding for a minute, at
  most three times in 10 minutes, with its windows as it last saved them. The user is told, and the audit
  event `runtime.restarted` records it. A desk started with `--dev` does not. See `docs/resilience.md`.
- f622510: The runtime opens a local bridge for each desk with apps of `type` `other`, so programs outside the
  desk, such as Node.js services, join its FDC3 bus and call its state, tokens and intent resolver. It
  listens on 127.0.0.1 only, and a program proves which app it is with a secret that the desk writes,
  each time it starts, to a file only the user may read. Machine policy closes it with `BridgeEnabled`.
  See `docs/bridge.md`.
- f622510: `qordia extension pack` writes the npm packages of an extension whose program is a binary: one for
  each platform, which npm installs only on that platform, and the extension's own, which lists them
  as optional dependencies and names each binary in its `process.bin`. Its users install it with npm
  alone and never compile. See docs/bridge.md.
  
  The module manifest's schema names the six platforms a binary may be for, as the type
  `ProgramPlatform`, so an editor flags any other name in `process.bin`.
- f622510: `qordia-shell --headless --manifest <file|URL>` runs a desk without windows, for continuous
  integration and for testing services against a desk: its desktop agent, its local bridge and its
  extensions run, and it opens no window, no webview, no tray icon and no dialog, and saves no layout.
  A desk that would wait for a person, or whose modules intercept broadcasts, does not start
  headless: the runtime ends with exit code 1 and says why on stderr. See
  `docs/bridge.md#a-desk-without-windows`.
- 1eb223a: Make and run a desk with Node.js alone: `npx create-qordia` writes a desk with two apps linked over
  FDC3, in React, Vue, Svelte or plain JavaScript, and `qordia dev` opens it with each app on a Vite
  dev server. `qordia run` opens a desk as its users see it, and `qordia add extension <name>
  --node | --rust | --dotnet` adds a program the desk starts, from a template.
  
  The CLI runs the signed Qordia runtime: from its cache, from the npm package of this computer's
  platform, or downloaded from the release or the mirror `QORDIA_RUNTIME_MIRROR` names, through the
  computer's proxy. It checks the release's signature, its version and every file's hash before it
  keeps or runs it. A desk names its runtime in the manifest's new `runtime.version`. See
  docs/cli.md.
  
  `qordia add app` and `qordia add module` add a web app or a web module from the templates.
  `qordia validate` checks a manifest, and the manifests of the modules in the desk's folders, as the
  runtime does, and with `--policy` a file of machine policy; each problem names its file, line,
  fix and docs. `qordia package` writes a desk for a web server, with the link and shortcuts that
  open it, and `--installer` an installer of the desk with its runtime, in the desk's name and icon.
  `qordia doctor` checks what desks need on a computer, and says which proxy and certificate
  authorities downloads use. `qordia diagnostics` writes a desk's diagnostics with its runtime.
  `qordia storage serve` runs the storage service a desk installs, and `qordia storage test` runs the
  Storage Protocol tests against any service.
  
  `qordia add theme` now changes only the manifest's `theme`, and keeps the rest as it is written.
- 7dabeb5: Machine policy has two new settings, `UpdateMode` (`off`, `managed` or `self`) and
  `UpdateChannel` (`stable` or `beta`): which versions of Qordia are fetched for the user, beside
  those installed, and where updates come from. `@qordia/protocol`'s `Policy` type has them, and
  `qordia validate` checks them. See `docs/policy.md`.
- 7dabeb5: A runtime release's statement may list the earlier versions it withdraws (`withdrawn` in
  `RuntimeRelease`), as a hole is known in them. The CLI refuses a statement that withdraws a version
  that is not earlier than its own.

### Patch Changes

- ebcd87a: On Windows, the CLI runs npm from the path only, never an `npm.cmd` or `npm.exe` in the folder it
  runs npm in, such as a theme folder `qordia theme validate` checks.
- e4c2b08: A window that the desk opens or moves on a monitor of another scale keeps its size. Before, Windows
  took a pixel or two from it each time, so a window on such a monitor shrank at each start.
- 7dabeb5: The CLI trusts Qordia's release key, whose `kid` is `fbGzrwqzto_LSLpxkcS_UHwNQ6z8Ki5zLWao_fHfR_c`,
  so it runs the runtimes Qordia publishes.
- 7dabeb5: Adds `RuntimeChannel`, the file at `https://qordia.app/releases/<channel>.json` that names the
  newest release of the runtime on a channel, which a runtime the launcher started reads to learn of
  an update. A runtime release's statement and a channel's file may now hold fields and platforms a
  reader does not know, which it ignores, so that a later release may add some without breaking the
  CLIs and runtimes already installed.
  
  The CLI's library exports `RUNTIME_FOLDER`, the folder of a runtime's files beside its statement,
  which the launcher reads by the same name.
- 7dabeb5: A runtime in the CLI's cache that holds a file its release did not list is fetched and checked
  again, as one whose file changed size already was. The CLI checks a runtime's files by the same
  rule as the launcher, in the runtime's own code.
- ca361c0: `qordia audit verify`, given no files, reads them from the runtime's new folder, named
  `app.qordia.desktop` after the project's domain where it was `dev.qordia.desktop`. The `$schema`
  address of a manifest, module, theme or catalog is now under `https://qordia.app/schemas/`.
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
  - @qordia/theme@0.1.0-rc.0
