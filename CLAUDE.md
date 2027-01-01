# Qordia

An open-source desktop interop platform built on Tauri 2. It runs many web apps in native windows. It shares context and intents between them through FDC3 3.0. Developers extend it with modules written in TypeScript, Rust, or any language via a local bridge.

## Product principles
- Developer experience comes first. A web developer gets two linked apps running within 5 minutes of `npx create-qordia`.
- Follow standards before adding our own APIs. `window.fdc3` is pure FDC3 3.0. FDC3 3.0 apps, and FDC3 2.x apps that use no APIs removed in 3.0, run unchanged. There is no 2.2 agent or facade unless milestone E10 is done. Our extras live in `@qordia/platform`.
- Keep the kernel small. Everything beyond the kernel is a module on the public module API, including our own dock, notifications and launcher.
- Secure by default. Each app gets only the permissions its manifest declares. Refresh tokens never reach a webview.
- Windows is the first-class target, macOS second, Linux later.
- **Zero compile for app developers.** About 95% of developers never install Rust or a C++ toolchain and never compile anything. They install npm packages, the CLI downloads a signed prebuilt runtime, and an app is a manifest entry plus a URL or a static web bundle. Rust is only for core contributors and for optional native extensions.
- **Configure at run time, never at build time.** The same signed runtime binary runs any desk. Manifest, branding, modules and auth settings are read when the runtime starts, from a file path or a URL.

## Who builds what

| Audience | Share | What they touch | Toolchain |
|---|---|---|---|
| App developers | ~95% | `qordia.json` manifest, web apps (any framework), npm modules, `@qordia/*` SDKs, `@qordia/node` for backend services | Node.js only |
| Native extension authors | ~4% | Out-of-process extensions in any language (Rust, Go, .NET, Python), shipped as prebuilt binaries inside npm packages | Their own language |
| Core contributors | ~1% | Rust crates, runtime builds, custom runtimes with in-process Tauri plugins | Rust plus Tauri prerequisites |

## Engineering standards (mandatory)
Read docs/ENGINEERING_STANDARDS.md before writing code. In short:
- Rust follows NASA/JPL "Power of 10" rules, adapted for Rust. That means simple control flow and no recursion, every loop and queue bounded, functions of 60 lines or fewer, invariants asserted, and no unwrap, expect or panic outside tests. It also means no unsafe code outside the `qordia-sys-*` crates (ADR 0010), and zero warnings.
- Architecture is hexagonal (ports and adapters). Domain crates are pure Rust with no Tauri, no I/O and no async runtime. Adapters implement ports. The shell is only a composition root.
- One source of truth for everything: JSON Schemas generate the types, and one crate owns each concept. Duplicate code blocks fail CI.
- `cargo xtask check` must pass before every commit.

## Architecture (do not change without an ADR in docs/adr/)

Dependency direction is strictly inward: `shell -> adapters -> runtime -> domain -> core`. Inner crates never import outer ones, and CI checks this. Beside the core sits the `sys` layer, the `qordia-sys-*` crates: only adapters may depend on them, and they depend on no crate of ours (ADR 0010).

Rust (`crates/`):
- `qordia-core`: shared primitives only. These are typed ids, bounded collections, the error model, `Clock` and `IdGen` ports, limits and assertion helpers. It has no domain logic.
- `qordia-types`: types generated from `schemas/`. It holds no hand-written logic.
- Domain crates. Each is pure, synchronous where possible, and defines its own ports as traits:
  - `qordia-manifest`: the platform manifest (`qordia.json`): parsing, checks with a JSON path and a fix for every problem, and the typed apps (web and native, with the arguments that a context gives a native one), workspaces, branding, theme, strings and team file (`schemas/team.v1.json`)
  - `qordia-fdc3`: desktop agent (channels, intents, routing, resolution), with a `Transport` port, and a `Judge` port that holds the desk's rules for its apps
  - `qordia-windows`: window registry, geometry, monitor clamping, where windows meet as the user drags them, which stay together and which share one frame as tabs (ADR 0030), with a `WindowHost` port, and an `Approver` port, whose windows ask the user to approve what agents do
  - `qordia-permissions`: manifest permissions to capability decisions, and what the user may take out of each window
  - `qordia-agents`: what agents may do (ADR 0023). An agent is an app whose manifest entry has an `agent` section. It has the catalogue of tools, each agent's grant, what each platform command and FDC3 request asks for, which of them the user approves (ADR 0024), the program that an agent outside the desk runs in, which the user lets in (ADR 0025), what an agent may ask of models and MCP servers outside the desk, and what of a request goes on (ADR 0026), and the calls an agent has left in a minute
  - `qordia-auth`: token broker logic, scope checks, session policy, with `SecretStore` and `IdpClient` ports
  - `qordia-workspace`: snapshots, schema migrations, conflict policy, with a `StateStore` port
  - `qordia-modules`: module manifests (`qordia-module.json`), the module registry, contribution resolution, interceptor chain, settings and their scopes, slots, and the `.tgz` reader (feature `tgz`) that pinned modules, themes and string packages share
  - `qordia-policy`: machine policy (`schemas/policy.v1.json`): the levels and their precedence, the decisions they make (which desks open, signed desks, which modules run, what a desk keeps on disk, which CAs and client certificates the runtime trusts and presents, how long a desk works offline, whether desks have agents and which, whether desks start native apps and which programs, what users may take out of windows, which settings are locked, which versions of Qordia run and are fetched), with a `PolicySource` port; and what a release of the runtime is: its signed statement (`schemas/runtime-release.v1.json`), the files its folder holds, and the oldest WebView2 it runs on
  - `qordia-releases`: which of the runtime versions a computer keeps side by side opens a desk (its pin, the channel, versions withdrawn or that crashed), when to check for an update and what to fetch, and which versions to remove, with a `RuntimeStore` port (ADR 0021)
  - `qordia-theme`: themes (`qordia-theme.json`, `schemas/theme.v1.json`) in the W3C design tokens format 2025.10: reading a package, resolving it by mode over the default theme, the manifest's overrides and the team's tokens, the token contract (`schemas/theme-tokens.v1.json`), checks with a fix for every problem, WCAG 2.2 contrast, and the system's look, with `ThemeSource` and `SystemAppearance` ports
  - `qordia-strings`: strings for people by locale: the catalogs of modules, themes and string packages (`schemas/strings.v1.json`, `schemas/catalog.v1.json`), locale chains and fallback, read through `ThemeSource`
  - `qordia-audit`: audit records (`schemas/audit-event.v1.json`): the events and what a record says of each, the hash chain that seals them, holding back repeats, and what records, telemetry and diagnostics may show, with `AuditSink` and `Telemetry` ports; and the installations that heartbeats tell of (`schemas/fleet.v1.json`), with a `Fleet` port
- `qordia-runtime`: the application layer. It holds use cases (launch app, save workspace, sign in) and the internal event bus. It depends only on domain crates and their ports.
- Adapters. Each implements ports and holds no business rules:
  - `qordia-adapter-tauri`: `WindowHost`, `Approver` and `Transport` over Tauri IPC, and `SystemAppearance` from WinRT and from AppKit on macOS; it draws the desk's frame, title bars and tray, makes the windows that apps share as tabs, which borrow the page of each app's own window, and serves the theme's assets and the runtime's own pages (splash, About, approvals)
  - `qordia-adapter-sqlite`: `StateStore`, in a file that SQLCipher encrypts
  - `qordia-adapter-http`: remote `StateStore` and `IdpClient`, `Outbound`, which carries what agents ask of models and MCP servers, and `Network`, which makes every HTTP client of the runtime so each follows the computer's certificates and proxies (ADR 0012); `AuditSink` to syslog, OTLP, Splunk and HTTP, `Telemetry` and metrics over OTLP, and the crash upload; and what Qordia's own services share: how they run, who sends a request, by their access token, and how it is refused
  - `qordia-adapter-postgres`: `StateStore` for the state service, and `Fleet` for the admin service
  - `qordia-adapter-keyring`: `SecretStore`
  - `qordia-adapter-policy`: `PolicySource` from the Windows registry, macOS managed preferences and `/etc/qordia/policy.json`; and on Windows the writer of machine policy, which the MSI's `POLICYFILE` uses
  - `qordia-adapter-releases`: `RuntimeStore` over folders: the runtimes a computer keeps side by side, in the user's folder and an installer's, and the facts recorded of them; and `Runs`, which starts their programs and tells which run; and on Windows whether an installed launcher opens `qordia://` links
  - `qordia-adapter-audit`: `AuditSink` to the rotating audit files, the folder the runtime keeps things in on the computer, the log files of the runtime and the launcher, who and where a desk's records come from, what its processes use, its crash dumps, the id of the installation, the diagnostics zip, and the watcher process that starts the runtime again after it crashes or hangs
  - `qordia-adapter-bridge`: `Transport` over a local authenticated WebSocket (FDC3 Desktop Agent Communication Protocol), used by `@qordia/node` and out-of-process extensions, and `Processes`, which starts and ends the programs of those extensions, and finds, checks and starts native apps (ADR 0031)
  - `qordia-adapter-wasm`: the runtime compiled to WebAssembly for `@qordia/testing`, with in-memory adapters
  - `qordia-adapter-theme-wasm`: `qordia-theme` and `qordia-strings` compiled to WebAssembly for `@qordia/theme/engine`, so the CLI checks and resolves a theme as the runtime does
  - `qordia-adapter-cli-wasm`: what `@qordia/cli` checks as the runtime does, compiled to WebAssembly: a signed release of the runtime (`qordia-policy`), its package's `.tgz` (`qordia-modules`), and the names and versions a manifest gives (`qordia-manifest`)
- `qordia-sys-*`: system calls that no safe crate wraps, and nothing else, behind a safe API. These are the only crates where `unsafe` code may appear: each call allows it per function and documents each block with `// SAFETY:` (ADR 0010).
  - `qordia-sys-windows`: app bars over `SHAppBarMessage`, so the dock can keep an edge of the screen; the proxies WinHTTP names for a URL; signing in to a proxy as the logged-on user through SSPI; the WebView2 environment, with its crash dumps, single sign-on and profiles; which processes run a webview's pages, and when one ends or hangs; which processes are behind a connection to the bridge; what a user picks in a window's system menu, and when it opens; when a user drags a window, and where to; the icon the taskbar shows for a window; lending a webview's page to another window; and for native apps, starting a program in a job object, a file held and who signed it, and asking a program's windows to close
- `qordia-plugin-*`: thin Tauri plugins for features built into the official runtime (snapping, hotkeys, tray). Third parties do not need these; see "extension tiers" below.
- `xtask`: repo automation (`cargo xtask check`, codegen, dependency-direction check, release artifacts).

Apps and services:
- `apps/shell`: the Tauri 2 app, shipped as the signed prebuilt **Qordia runtime**. It is a composition root only: it builds adapters, injects them into the runtime and registers commands. It holds no logic and no customer-specific configuration. It reads the manifest at start-up (`--manifest <path|url>` or `qordia://launch?manifest=<url>`).
- `apps/site`: the website, qordia.app (ADR 0016): VitePress with our own theme. Its docs pages are the files of `docs/`, and `src/nav.ts` is their sidebar. A change to `docs/` is a change to the site.
- `apps/launcher`: the launcher, a Tauri app with no window and a composition root like the shell (ADR 0021). Where it is installed it owns `qordia://` links, picks the runtime version each desk opens on, so each desk can pin `runtime.version` in its manifest, fetches and checks it if need be, and starts it.
- `services/state-server`: the reference central state service (axum plus Postgres). It reuses `qordia-types`, `qordia-workspace` and `qordia-audit`, and leaves conflicts to the desk (ADR 0007). It is one implementation of the Storage Protocol v1 (ADR 0008).
- `services/admin-server`: the admin service (axum, and Postgres for the fleet): the desks IT signed and the files they name, their apps as FDC3 app directories filtered by role, and how many installations run which version (ADR 0015). It holds no signing key.

TypeScript (`packages/`):
- `protocol`: types generated from `schemas/`, plus the single IPC client (request/response, events, errors). Every other package uses it, and none talks to Tauri directly.
- `sdk-fdc3`: the preload script that injects `window.fdc3`. It is a thin mapping onto `protocol`. Also the guard script of windows that the user may not print or save from.
- `platform`: the `@qordia/platform` API (windows, workspaces, state, notifications, auth, events, an agent's tools, and `gateway`, its way to models and MCP servers).
- `agent`: `@qordia/agent`, an agent's tools for any agent loop, in the shape of an MCP client: the desk's own, and those of the MCP servers that the manifest lists, each pinned as its server first described it (ADR 0027). `@qordia/agent/ai-sdk` gives them to the AI SDK. It has no agent loop.
- `copilot`: `@qordia/copilot`, the copilot that a desk installs with `qordia add copilot`: an agent app of one page, built on public packages alone, whose loop is the AI SDK's. The runtime does not know it (ADR 0029).
- `module`: `defineModule()` plus the contribution-point types.
- `react`: hooks over `platform`.
- `ui-kit`: `@qordia/ui-kit`, the look and controls of Qordia's own modules, from the desk's theme tokens. Any module or app may use it.
- `strip`: the page with the tabs of a window that apps share, and the script by which the pages of apps go between tabs from the keyboard. It is not published: `cargo xtask codegen` bundles both into `qordia-adapter-tauri`.
- `theme`: `@qordia/theme`, generated from the token contract: the default theme as CSS, Tailwind v4 utilities over it and each token's CSS name, for apps; and `@qordia/theme/engine`, the theme engine in WebAssembly, for Node.js.
- `i18n`: `@qordia/i18n`, string catalogs by locale with fallback, placeholders, plurals and text direction, which Qordia's own modules use.
- `testing`: an in-memory transport, so the SDK runs in Vitest without the shell. Prefer running the real `qordia-fdc3` compiled to WASM behind it, so there is no second agent implementation. It also has a scripted model, and an MCP client of a test desk (`@qordia/testing/mcp`).
- `node`: `@qordia/node`, a standalone Node.js SDK for headless and backend services. It joins the desktop's FDC3 bus over the local bridge (broadcast, listen, raise and handle intents), and calls the state service, the auth broker and an agent's tools. It has the same API shape as the browser SDK and is built on `@qordia/protocol`.
- `mcp-server`: `@qordia/mcp-server`, which an MCP client such as Claude Desktop starts with `npx`: the desk's tools and channels over MCP, as one of the desk's agents (ADR 0025). It joins over the bridge with `@qordia/node`, opens no port, and holds no rules. As a library it serves a desk to one MCP client, for `@qordia/testing`. Its version is the CLI's.
- `cli`: the `qordia` CLI. It downloads, verifies and caches the prebuilt runtime, and never requires Rust. `create` and `add app|module|extension` write desks and their parts from `templates/`, `add app --native` lists a program on the computer, `add agent` writes an agent from `templates/`, or makes an MCP client one and sets the client up, `add copilot` installs `@qordia/copilot`, and `remove agent` takes any of them out, `key set` and `key remove` keep the keys that a desk signs in to its agents' endpoints with, `dev` and `run` open a desk, `validate` checks a desk or a policy file as the runtime does, `package` writes a desk for a web server or an installer of it with its runtime, `doctor` and `diagnostics` check a computer and collect a desk's diagnostics, its theme commands check, start, preview and add themes, `storage serve` and `storage test` run the storage service a desk installs and the protocol tests against any service, `verify` checks a file of a Qordia release by its attestations, and `qordia extension pack` writes the npm packages of an extension's binaries.
- `create-qordia`: `npx create-qordia`, which runs `qordia create`.
- `runtime-<os>-<arch>`: platform packages (`@qordia/runtime-win32-x64`, `-win32-arm64`, `-darwin-universal`, `-linux-x64`) that carry the signed runtime binary as optional dependencies of the CLI, the same pattern esbuild uses. A direct download from release assets is the fallback.
- `storage-server`: `@qordia/storage-server`, the Node storage service (Storage Protocol v1, ADR 0008), also built as a Docker image, of the versions `pnpm-lock.yaml` pins (`image/`), with a Helm chart. It checks tokens and limits and keeps users apart by the token; a provider package holds the documents. Its commands delete the documents of users who left. The desk never holds database credentials.
- `storage-provider-kit`: the `StorageProvider` interface, `MemoryProvider`, the provider contract tests (`checkProvider`) and scan helpers.
- `storage-postgres`, `storage-sqlserver`, `storage-mongodb`, `storage-s3`: the first-party providers, configured by environment variables.
- `storage-conformance`: the protocol test suite and its CLI, for any storage service in any language. Every first-party service passes it.

Extension tiers (no tier requires recompiling the runtime):
1. Web modules: npm packages with a module manifest and a JS bundle, loaded at run time.
2. Out-of-process extensions: a prebuilt binary in any language, shipped in an npm package (with per-platform optional dependencies) and connected over the bridge.
3. In-process Tauri plugins: only for core contributors or companies building a custom runtime (documented, not the default path).

Other:
- `modules/*`: first-party web modules (dock, notification-center, launcher, intent-resolver, settings, inspector). They use only public packages.
- `policy/`: the Group Policy templates (ADMX and ADML), the macOS profile and the sample `policy.json`, generated from `schemas/policy.v1.json` by `cargo xtask codegen`.
- `schemas/`: JSON Schemas for the manifest, module manifest, workspace snapshot, theme and its token contract, strings, team file and IPC messages. These are the single source of truth. FDC3 message schemas are vendored from `@finos/fdc3-schema` 3.0 into `schemas/ipc/fdc3/` and never hand-written; Qordia's own messages live in `schemas/ipc/qordia/`.
- `examples/*`: sample apps (blotter, chart, news) used by the tests and templates, `orders`, whose one app opens three of its routes as tabs (`orders-desk.json`), `native-desk.json`, whose blotter charts in Microsoft Edge as a native app, `copilot`, which has the copilot installed for the example desk, and `storage-python`, a storage service in Python that passes `@qordia/storage-conformance`.
- `templates/`: what `qordia create` and `qordia add` write. A desk (`desk`), its apps in React, Vue, Svelte and plain JavaScript (`app-*`, over `app-common`), an agent as a page or a Node.js program (`agent-web` and `agent-node`, over `agent-common` and the model of `agent-model-*`), a web module (`module`), the skills that AI coding tools get (`skills`), and extensions in Node.js, Rust and .NET (`extension-*`); the Rust and .NET ones each have a workflow that publishes their binaries as npm packages for each platform. `pnpm test:extensions` installs the three extensions with npm and runs them on the desk, and `pnpm test:create` makes desks from the others with no Rust on the PATH.

## Tech choices
- Rust stable, edition 2021 or newer, Tauri 2.x (pinned in Cargo.lock), serde, thiserror, tracing. tokio is used in adapters and the runtime only, never in domain crates.
- Codegen: `typify` (or `schemars` round-trip) for Rust, `json-schema-to-typescript` for TS.
- Auth: our own OpenID Connect client rules in `qordia-auth`, `jsonwebtoken`, `keyring-core`, and `tauri-plugin-deep-link` (ADR 0005).
- Official Tauri plugins: single-instance, window-state, updater, notification, deep-link, global-shortcut.
- TypeScript 5 strict, pnpm workspaces, tsup, Vite, Vitest, `@finos/fdc3` and `@finos/fdc3-schema` 3.0.x (pinned) for types and schemas. Node.js 22 or later for every package and the CLI; the CLI downloads the runtime only on Node.js 22.21 or 24.5 and later, which use the computer's proxy and certificates.
- Quality tools: clippy (pedantic plus selected restriction lints), rustfmt, cargo-deny, cargo-vet, pnpm audit, cargo-machete, cargo-llvm-cov, cargo-fuzz, proptest, miri (core and domain crates), eslint (strict-type-checked), prettier, jscpd. Releases use Changesets.

## Commands
- `pnpm i && pnpm build`: build all packages
- `pnpm dev`: run the shell with the example apps and hot reload
- `cargo xtask check`: run every quality gate (fmt, clippy, deny, vet, audit, machete, deps-direction, jscpd, tests, coverage thresholds)
- `cargo xtask codegen`: regenerate Rust and TS types from `schemas/`
- `pnpm test`: run Vitest; `cargo test --workspace` runs the Rust tests
- `pnpm conformance`: run the FDC3 3.0 conformance suite against the shell (and over the bridge once M7 is done)

## Working rules
- Work milestone by milestone from docs/BUILD_PLAN.md, in the execution order at the top of its Part C. It mixes the original milestones (M0 to M9) and the enterprise milestones (E1 to E12). Finish each one's acceptance checks and quality gates before moving on.
- Design first: show the ports (traits), schemas or .d.ts for approval before implementing.
- Protect the zero-compile path: any feature an app developer uses must work with the prebuilt runtime and Node.js only. If a design needs a runtime rebuild for app developers, stop and write an ADR.
- Before writing new code, search for an existing crate, port or helper that already does it. Extend it, never copy it.
- Write tests with every feature. Unit-test domain crates with fake adapters, and add property tests for anything with invariants.
- Review every step before committing it. Check the change for unused code, correctness, AI slop (filler comments, docs that restate the code, redundant config) and over-engineering (abstractions, options or APIs nothing uses yet). Use `/code-review` and `/simplify`, fix what holds up, and rerun the gates.
- Public API changes need an update to `docs/` and a changeset.
- Never commit secrets, tokens, certificates or real tenant IDs. Use `.env.example`.
- Do not use OpenFin, Here, io.Connect or Finsemble names or copy their APIs verbatim.
- Prefer small PR-sized commits with clear messages.

## Enterprise milestones
- Run an E milestone only when the milestones listed under "Needs" in its heading are done.
- Before designing an M milestone, check whether an E milestone plans the same area differently, and say so in the design step.
- Once an E milestone is done, its acceptance checks stay part of the definition of done for every later milestone.
- Machine policy beats the manifest once E2 is done. Any new setting is checked against policy before use.
- E milestones add new crates (`qordia-policy`, `qordia-audit`, `qordia-theme`) and packages. Add each one to the Architecture section above when its milestone is done.

## AI milestones
The AI milestones (AI0 to AI9 in docs/BUILD_PLAN.md) put agents on the desk. Each follows these rules; "Rules for every AI milestone" there has them in full.
- **Agents are apps**: a manifest entry with an `agent` section. There is no second identity system.
- **The rules follow the app, not the API.** Pages, the bridge, platform calls and MCP tools all pass one check. A new platform command or FDC3 request is closed to agents until `qordia-agents` places it.
- **Standards first.** MCP, MCP Apps, FDC3 3.0 and each model provider's own API. Qordia adds no agent protocol of its own.
- **No model in the kernel.** The runtime never calls a model. It holds credentials, applies rules and keeps records.
- **Approvals fail closed.** A timeout, a closed window, a locked session, a sign-out or a headless desk means no.
- **Policy narrows** what desks may do. A setting that is not set allows what the manifest asks for.
- **Model keys stay out of pages and programs**, like refresh tokens.
- **What the desk gives an agent is labelled** with its FDC3 metadata, so the agent can treat it as data.
- **Records, not contents.** Audit records never hold arguments, contexts, prompts or answers.
- **Few tools, at the level of a task.** An app adds a tool only for an intent it marks for agents.
- **Bounded.** Each limit is in `qordia-core`'s `limits.rs`, with a boundary test.
- **Zero compile.** Agents run in pages or on Node.js.

## Native app milestones
NA1 to NA7 in docs/NATIVE_APPS_PLAN.md let desks start native programs, and apps call each other directly. Each follows these rules; that file has them in full.
- A native app is an app entry of `type` `native`. It uses the same `Processes` port, bridge, FDC3 agent, permissions and audit as everything else. Never add a second launcher or, unless NA6 is approved, a second transport. The bridge carries FDC3's messages and Qordia's platform calls and events (`qordiaCallRequest`, `qordiaCallResponse`, `qordiaEvent`), and no third kind.
- Pages ask for an app id. Only the manifest names a program, and only machine policy lets a desk from the network start one.
- Start programs directly with a list of arguments, never through a shell, a script or a shortcut, and never elevated.
- A context put into arguments is untrusted input: one placeholder never makes more than one argument or an option.
- Ask windows to close; never end a native app's process unless its entry says `closeWithDesk`.
- Audit records name the program, never its arguments.
- FDC3 is the default between apps. Services (NA7) are for direct calls between apps written to work together. They are platform commands and events, never part of `window.fdc3`, and an app provides or uses only those its entry lists.
- Windows first. Desk authors never compile anything.

## FDC3 3.0 in later milestones
- All FDC3 wire mapping goes through the one shared codec, for every transport.
- M5: workspace snapshots store channel contexts with their FDC3 `ContextMetadata`, and restore respects cleared contexts.
- M6: the intent-resolver module follows the FDC3 3.0 `newInstance` and intent listener conflict rules. Notification actions raise intents with metadata.
- M7: the bridge speaks FDC3 3.0 DACP through the shared codec, the FDC3 3.0 conformance suite also runs over the bridge, and `@qordia/node` exposes the FDC3 3.0 API.
- M8: templates and generated sample apps use only FDC3 3.0 APIs.
