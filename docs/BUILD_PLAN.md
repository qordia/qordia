# Claude Code build plan: Qordia, a Tauri desktop interop platform

This plan is meant for Claude Code. It builds an open, developer-friendly platform for desktop interop on Tauri 2 and FDC3.

Background and reasoning are in the plan doc: https://claude.ai/artifact/XRwePVonDqH2yvh8p9Rus6

## How to use this file

1. Create an empty repository and open Claude Code in it.
2. Save **Part A** as `CLAUDE.md` at the repo root. Claude Code reads it in every session.
3. Save **Part B** as `docs/ENGINEERING_STANDARDS.md`. CLAUDE.md points to it, and CI enforces it.
4. Save this whole file as `docs/BUILD_PLAN.md`.
5. Run the milestones in **Part C** one at a time. Paste the milestone's "Prompt" block into Claude Code. Start each prompt in plan mode (Shift+Tab) so you can review the plan before any code is written.
6. Only start the next milestone when every acceptance check on the current one passes, including the quality gates.
7. **Added 3 Dec 2026, after M4:** enterprise milestones E1 to E12 now sit between the M milestones, in the order given at the top of Part C. M0 to M9 are unchanged. Part A below is the original CLAUDE.md. The repo's `CLAUDE.md` was updated on the same day for FDC3 3.0 and the E milestones (see `plans/CLAUDE.md`); where they differ, the repo's `CLAUDE.md` wins.

The product is **Qordia**. Use `qordia` for the CLI, crate and package names, `@qordia` as the npm scope, and `Qordia` in user-facing text. A good macOS bundle id is `app.qordia.desktop` and the sign-in URL scheme is `qordia://`. Reserve the npm org, crates.io name and GitHub org, and check the domain and trademark before a public launch.

---

# Part A: CLAUDE.md

```markdown
# Qordia

An open-source desktop interop platform built on Tauri 2. It runs many web apps in native windows. It shares context and intents between them through FDC3 2.2. Developers extend it with modules written in TypeScript, Rust, or any language via a local bridge.

## Product principles
- Developer experience comes first. A web developer gets two linked apps running within 5 minutes of `npx create-qordia`.
- Follow standards before adding our own APIs. `window.fdc3` is pure FDC3 2.2, and existing FDC3 apps must run unchanged. Our extras live in `@qordia/platform`.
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
- Rust follows NASA/JPL "Power of 10" rules, adapted for Rust. That means simple control flow and no recursion, every loop and queue bounded, functions of 60 lines or fewer, invariants asserted, and no unwrap, expect or panic outside tests. It also means no unsafe code and zero warnings.
- Architecture is hexagonal (ports and adapters). Domain crates are pure Rust with no Tauri, no I/O and no async runtime. Adapters implement ports. The shell is only a composition root.
- One source of truth for everything: JSON Schemas generate the types, and one crate owns each concept. Duplicate code blocks fail CI.
- `cargo xtask check` must pass before every commit.

## Architecture (do not change without an ADR in docs/adr/)

Dependency direction is strictly inward: `shell -> adapters -> runtime -> domain -> core`. Inner crates never import outer ones, and CI checks this.

Rust (`crates/`):
- `qordia-core`: shared primitives only. These are typed ids, bounded collections, the error model, `Clock` and `IdGen` ports, limits and assertion helpers. It has no domain logic.
- `qordia-types`: types generated from `schemas/`. It holds no hand-written logic.
- Domain crates. Each is pure, synchronous where possible, and defines its own ports as traits:
  - `qordia-manifest`: the platform manifest (`qordia.json`): parsing, checks with a JSON path and a fix for every problem, and the typed apps, workspaces and branding
  - `qordia-fdc3`: desktop agent (channels, intents, routing, resolution), with a `Transport` port
  - `qordia-windows`: window registry, geometry, monitor clamping, snapping maths, with a `WindowHost` port
  - `qordia-permissions`: manifest permissions to capability decisions
  - `qordia-auth`: token broker logic, scope checks, session policy, with `SecretStore` and `IdpClient` ports
  - `qordia-workspace`: snapshots, schema migrations, conflict policy, with a `StateStore` port
  - `qordia-modules`: module registry, contribution resolution, interceptor chain
- `qordia-runtime`: the application layer. It holds use cases (launch app, save workspace, sign in) and the internal event bus. It depends only on domain crates and their ports.
- Adapters. Each implements ports and holds no business rules:
  - `qordia-adapter-tauri`: `WindowHost` and `Transport` over Tauri IPC
  - `qordia-adapter-sqlite`: `StateStore`
  - `qordia-adapter-http`: remote `StateStore` and `IdpClient`
  - `qordia-adapter-keyring`: `SecretStore`
  - `qordia-adapter-bridge`: `Transport` over a local authenticated WebSocket (FDC3 Desktop Agent Communication Protocol), used by `@qordia/node` and out-of-process extensions
- `qordia-plugin-*`: thin Tauri plugins for features built into the official runtime (snapping, hotkeys, tray). Third parties do not need these; see "extension tiers" below.
- `xtask`: repo automation (`cargo xtask check`, codegen, dependency-direction check, release artifacts).

Apps and services:
- `apps/shell`: the Tauri 2 app, shipped as the signed prebuilt **Qordia runtime**. It is a composition root only: it builds adapters, injects them into the runtime and registers commands. It holds no logic and no customer-specific configuration. It reads the manifest at start-up (`--manifest <path|url>` or `qordia://launch?manifest=<url>`).
- `apps/launcher`: a tiny launcher that installs and selects side-by-side runtime versions, so each desk can pin `runtime.version` in its manifest.
- `services/state-server`: the reference central state service (axum plus Postgres). It reuses `qordia-types` and `qordia-workspace` so client and server share one conflict policy.

TypeScript (`packages/`):
- `protocol`: types generated from `schemas/`, plus the single IPC client (request/response, events, errors). Every other package uses it, and none talks to Tauri directly.
- `sdk-fdc3`: the preload script that injects `window.fdc3`. It is a thin mapping onto `protocol`.
- `platform`: the `@qordia/platform` API (windows, workspaces, state, notifications, auth, events).
- `module`: `defineModule()` plus the contribution-point types.
- `react`: hooks over `platform`.
- `testing`: an in-memory transport, so the SDK runs in Vitest without the shell. Prefer running the real `qordia-fdc3` compiled to WASM behind it, so there is no second agent implementation.
- `node`: `@qordia/node`, a standalone Node.js SDK for headless and backend services. It joins the desktop's FDC3 bus over the local bridge (broadcast, listen, raise and handle intents), and calls the state service and auth broker. It has the same API shape as the browser SDK and is built on `@qordia/protocol`.
- `cli`: the `qordia` CLI and `create-qordia`. It downloads, verifies and caches the prebuilt runtime, and never requires Rust.
- `runtime-<os>-<arch>`: platform packages (`@qordia/runtime-win32-x64`, `-win32-arm64`, `-darwin-universal`, `-linux-x64`) that carry the signed runtime binary as optional dependencies of the CLI, the same pattern esbuild uses. A direct download from release assets is the fallback.

Extension tiers (no tier requires recompiling the runtime):
1. Web modules: npm packages with a module manifest and a JS bundle, loaded at run time.
2. Out-of-process extensions: a prebuilt binary in any language, shipped in an npm package (with per-platform optional dependencies) and connected over the bridge.
3. In-process Tauri plugins: only for core contributors or companies building a custom runtime (documented, not the default path).

Other:
- `modules/*`: first-party web modules (dock, notification-center, launcher, intent-resolver, inspector). They use only public packages.
- `schemas/`: JSON Schemas for the manifest, module manifest, workspace snapshot and IPC messages. These are the single source of truth.
- `examples/*`: sample apps (blotter, chart, news) used by the tests and templates.

## Tech choices
- Rust stable, edition 2021 or newer, Tauri 2.x (pinned in Cargo.lock), serde, thiserror, tracing. tokio is used in adapters and the runtime only, never in domain crates.
- Codegen: `typify` (or `schemars` round-trip) for Rust, `json-schema-to-typescript` for TS.
- Auth: our own OpenID Connect client rules in `qordia-auth`, `jsonwebtoken`, `keyring-core`, and `tauri-plugin-deep-link` (ADR 0005).
- Official Tauri plugins: single-instance, window-state, updater, notification, deep-link, global-shortcut.
- TypeScript 5 strict, pnpm workspaces, tsup, Vite, Vitest, `@finos/fdc3` for types.
- Quality tools: clippy (pedantic plus selected restriction lints), rustfmt, cargo-deny, cargo-machete, cargo-llvm-cov, cargo-fuzz, proptest, miri (core and domain crates), eslint (strict-type-checked), prettier, jscpd. Releases use Changesets.

## Commands
- `pnpm i && pnpm build`: build all packages
- `pnpm dev`: run the shell with the example apps and hot reload
- `cargo xtask check`: run every quality gate (fmt, clippy, deny, machete, deps-direction, jscpd, tests, coverage thresholds)
- `cargo xtask codegen`: regenerate Rust and TS types from `schemas/`
- `pnpm test`: run Vitest; `cargo test --workspace` runs the Rust tests
- `pnpm conformance`: run the FDC3 conformance suite against the shell

## Working rules
- Work milestone by milestone from docs/BUILD_PLAN.md. Finish its acceptance checks and quality gates before moving on.
- Design first: show the ports (traits), schemas or .d.ts for approval before implementing.
- Protect the zero-compile path: any feature an app developer uses must work with the prebuilt runtime and Node.js only. If a design needs a runtime rebuild for app developers, stop and write an ADR.
- Before writing new code, search for an existing crate, port or helper that already does it. Extend it, never copy it.
- Write tests with every feature. Unit-test domain crates with fake adapters, and add property tests for anything with invariants.
- Review every step before committing it. Check the change for unused code, correctness, AI slop (filler comments, docs that restate the code, redundant config) and over-engineering (abstractions, options or APIs nothing uses yet). Use `/code-review` and `/simplify`, fix what holds up, and rerun the gates.
- Public API changes need an update to `docs/` and a changeset.
- Never commit secrets, tokens, certificates or real tenant IDs. Use `.env.example`.
- Do not use OpenFin, Here, io.Connect or Finsemble names or copy their APIs verbatim.
- Prefer small PR-sized commits with clear messages.
```

---

# Part B: docs/ENGINEERING_STANDARDS.md

```markdown
# Qordia engineering standards

These rules exist so the platform stays predictable, reusable and easy to review. They adapt NASA/JPL's "Power of 10" rules for safety-critical code (Gerard Holzmann, 2006) to Rust and TypeScript. Where a rule cannot be checked by a tool, code review enforces it.

## 1. Power of 10, adapted for Rust

| # | NASA rule | Qordia rule | Enforced by |
|---|---|---|---|
| 1 | Simple control flow; no goto, no recursion | No recursion (use explicit loops or work-lists). Nesting depth of 4 or less. Early returns over deep `if` chains. | clippy `excessive_nesting`, `cognitive_complexity` (threshold 15), review |
| 2 | Every loop has a fixed upper bound | Every loop over external input has an explicit bound from `qordia_core::limits`. Every channel and queue is bounded (never `unbounded_channel`). Retries have a maximum count and backoff. Every external `await` has a timeout. | review, `xtask` grep for `unbounded`, tests at the limits |
| 3 | No dynamic memory allocation after initialisation | Hard caps on sizes: context payload (1 MiB), listeners per channel, windows per app, modules, queue depths. Hot paths (message routing) reuse buffers and allocate within caps only. | `limits.rs`, tests that exceed every cap |
| 4 | Functions fit on one page | Functions of 60 lines or fewer, files of 400 lines or fewer, 7 parameters or fewer (use a struct beyond that). | clippy `too_many_lines = 60`, `too_many_arguments = 7`, `xtask` file-length check |
| 5 | At least two assertions per function | Make invalid states unrepresentable with validated newtypes ("parse, don't validate"). Assert remaining invariants with `debug_assert!` at function entry and exit in domain code. Use property tests (proptest) for every invariant. | review, proptest suites |
| 6 | Declare data at the smallest scope | Private by default, then `pub(crate)`, and `pub` only for the crate's intended API. No global mutable state: no `static mut`, and no lazy global singletons except tracing setup. | clippy `unreachable_pub`, review |
| 7 | Check every return value and parameter | No `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!` or unchecked indexing outside tests. All `Result`s are handled or propagated with context. `#[must_use]` on results and builders. `let _ =` only with a comment saying why. | clippy `unwrap_used`, `expect_used`, `panic`, `indexing_slicing`, `todo`, `let_underscore_must_use` (deny) |
| 8 | Limit the preprocessor | No custom `macro_rules!` outside `qordia-core`, and none without an ADR. No own proc-macros in phase 1. Feature flags are additive, and every combination builds in CI. | review, `cargo hack --each-feature` |
| 9 | Restrict pointer use | `#![forbid(unsafe_code)]` in every crate. If FFI is ever needed, it lives in one adapter crate with an ADR and `// SAFETY:` comments. No `Rc<RefCell<_>>` graphs; prefer owned data and message passing. Trait objects only at port boundaries. | `forbid(unsafe_code)`, review |
| 10 | Compile with all warnings; use static analysis | Zero warnings (`-D warnings`). clippy pedantic plus the restriction lints above. cargo-deny (advisories, licences, bans, duplicate versions). cargo-machete (unused deps). miri on core and domain crates. cargo-fuzz on every parser (manifest, IPC messages, workspace snapshots). | CI, `cargo xtask check` |

Workspace lint configuration (root `Cargo.toml`):

    [workspace.lints.rust]
    unsafe_code = "forbid"
    missing_docs = "warn"
    unreachable_pub = "deny"

    [workspace.lints.clippy]
    pedantic = { level = "deny", priority = -1 }
    unwrap_used = "deny"
    expect_used = "deny"
    panic = "deny"
    todo = "deny"
    unimplemented = "deny"
    indexing_slicing = "deny"
    let_underscore_must_use = "deny"
    print_stdout = "deny"
    dbg_macro = "deny"
    too_many_lines = "deny"
    cognitive_complexity = "deny"
    excessive_nesting = "deny"

Thresholds (`clippy.toml`): `too-many-lines-threshold = 60`, `cognitive-complexity-threshold = 15`, `excessive-nesting-threshold = 4`, `too-many-arguments-threshold = 7`.

## 2. Architecture patterns

Use these patterns, and only these, unless an ADR says otherwise:
- **Hexagonal architecture (ports and adapters).** Domain crates define traits for what they need (ports). Adapters implement them. Swapping SQLite for Postgres, or Tauri IPC for WebSocket, touches only an adapter.
- **Dependency inversion and a single composition root.** Only `apps/shell` (and `services/state-server`) build concrete adapters and wire them together.
- **Functional core, imperative shell.** Domain logic is pure functions over data: inputs in, decisions and events out. Side effects happen in the runtime and adapters. This makes domain code deterministic and easy to test.
- **Commands and events.** Use cases are explicit command handlers (`LaunchApp`, `SaveWorkspace`, `RaiseIntent`). State changes are published as typed events on one internal bus.
- **Typed newtypes and state machines.** Use `AppId`, `InstanceId`, `ChannelId` and `Scope`, not bare strings. Lifecycles (window, session, sync) are explicit enums with transition functions, and illegal transitions are unrepresentable.
- **Errors.** Each crate has one `thiserror` error enum. The runtime maps errors to one public error model in `qordia-types`, shared by Rust and TS.

Avoid: inheritance-style trait hierarchies, service locators, global registries, "manager" god-objects, and generic abstractions with only one implementation (the exception is ports, which always have a fake for tests).

## 3. Reuse and no duplication

- **Single source of truth.** Schemas generate types for both languages. The IPC protocol is defined once in `schemas/ipc/` and consumed by `qordia-types` and `@qordia/protocol`.
- **One owner per concept.** Each concept (channel routing, conflict policy, scope checks, geometry) lives in exactly one crate. The client and the state server share `qordia-workspace`, and the SDK test agent shares `qordia-fdc3` (via WASM).
- **Rule of three.** Extract a shared helper on the third occurrence, into the crate that owns the concept, not into a generic `utils`.
- **Duplicate detection.** jscpd runs over Rust and TS in CI. Any clone of 8 lines or 60 tokens or more fails the build. Generated code is excluded.
- **No copy-paste between adapters.** Shared adapter behaviour (retry, timeout, backoff) lives once in `qordia-core`.

## 4. TypeScript equivalents

- `strict: true`, `noUncheckedIndexedAccess`, `exactOptionalPropertyTypes`.
- eslint `strict-type-checked`, with `no-explicit-any`, `no-floating-promises`, `max-lines-per-function: 60`, `complexity: 10`, `max-depth: 4` and `no-restricted-syntax` for recursion in SDK code.
- Validate every value crossing a boundary (IPC, manifest, storage) with validators generated from the same schemas.
- Packages depend only on `@qordia/protocol` for transport. No package imports Tauri directly except `protocol`.

## 5. Testing and coverage

- Domain crates: 90% or more line coverage, with property tests for every invariant and fuzz targets for every parser.
- Adapters: integration tests against real dependencies (SQLite file, mock OIDC server, Postgres in Docker).
- SDK: Vitest against `@qordia/testing`. Shell: end-to-end smoke tests on Windows and macOS.
- Every limit in `limits.rs` has a test that hits it and checks the typed error.

## 6. Definition of done (every PR)

- `cargo xtask check` and `pnpm lint && pnpm test` pass, with no new warnings.
- No new duplication reported by jscpd, and no dependency-direction violations.
- New ports have a fake adapter for tests. New limits have boundary tests.
- Public API changes have docs and a changeset. Architecture changes have an ADR.
```

---

# Part C: Milestones

Each milestone has a goal, the tasks, acceptance checks and a prompt to paste. Every milestone also has to pass the Part B definition of done. The effort figures are rough guesses for one engineer working with Claude Code.

## Execution order (updated 3 Dec 2026, after M4)

M0 to M4 are done. Enterprise milestones E1 to E12 were added after the enterprise readiness review (https://claude.ai/artifact/TpfpPRTTWPL3c4D6bifSqX). They sit below in the order they run. No M milestone was changed.

| Order | Milestone | Needs first | Rough effort |
|---|---|---|---|
| 1 | E1: FDC3 3.0 upgrade | M4 | 1.5 to 2 weeks |
| 2 | E8: Security response, support and LTS | nothing (process work, can run alongside others) | a few days, plus a pen test |
| 3 | E2: Machine policy, trusted manifests and modules | M3 (module checks need M6) | 1.5 weeks |
| 4 | E3: Corporate network and identity | M4 | 1.5 to 2 weeks |
| 5 | E4: Audit, telemetry and diagnostics | M4 | 2 to 3 weeks |
| 6 | M5: State and layout management | M4 | 3 weeks |
| 7 | E12: Pluggable storage with no Rust | M5 | 2 to 3 weeks |
| 8 | M6: Module system and first-party modules | M5 | 3 weeks |
| 9 | E5: Theming and customisation | M6 for module parts | 2 to 3 weeks |
| 10 | E6: Data protection, isolation and RBAC | M5, M6, E2 | 2 weeks |
| 11 | E9: Resilience, multi-monitor, VDI and accessibility | M6 | 2 weeks |
| 12 | M7: Local bridge and Node.js SDK | M6 | 2 weeks |
| 13 | M8: Zero-compile CLI and templates | M7 | 2 weeks |
| 14 | M9: Distribution, updates and docs | M8 | 2 to 3 weeks |
| 15 | E7: Updates, supply chain and WebView2 governance | M9 (CI parts can start earlier) | 1.5 weeks |
| 16 | macOS parity | M9, and a Mac | 1 week |
| Any time | AI0: Docs and tools for AI coding tools | nothing | 1 week |
| 17 | AI1: Agents as apps: identity, grant and records | M7, E4, E6 | 3 weeks |
| 18 | AI2: Approvals and interrupt | AI1 | 2 weeks |
| 19 | AI3: The desk as an MCP server | AI2 | 1.5 to 2 weeks |
| 20 | AI4: The agent gateway | AI1, E3 | 2 to 2.5 weeks |
| 21 | AI5: Agents in TypeScript: SDK, templates and tests | AI3, AI4 | 1.5 weeks |
| 22 | AI6: The reference copilot | AI5 | 2 weeks |
| 23 | W1: Snapped windows and groups | M5, E9 | 3 weeks |
| 24 | W2: Tabs | W1 | 4 weeks |
| 25 | W3: Apps that come from another container | W2, and a list of their calls | 1 week |
| After the pilot | AI7: MCP Apps: agents' views as desk windows | AI4, AI6 | 2 weeks |
| After the pilot | AI8: Agent governance for IT | AI4 | 2 weeks |
| After the pilot | AI9: Beyond finance: a clinical desk over FHIRcast | AI6 | 1 week |
| After the pilot | E11: Coexistence, .NET client and procurement pack | E1, M7 | 2 weeks |
| Only if needed | E10: Optional FDC3 2.x compatibility package | E1 | 1 week |

Only E1 has to run before M5. E2 to E4 are placed before M5 because what they need is already done, but they can move later if the pilot needs M5 sooner.

The AI milestones AI0 to AI9 were added and approved on 20 Dec 2026. AI1 to AI6 run before the pilot and AI7 to AI9 after it. Their rules and the review behind them are under "AI milestones: agents on the desk" below.

The window milestones W1 to W3 were added and approved on 28 Dec 2026, to run before the pilot. They are under "Window milestones: snapped windows and tabs" below.

Rules for every E milestone:
- **Managed by default.** Machine policy beats the manifest (E2). Any new setting is checked against policy before use.
- **New domain crates stay pure**, like the existing ones: `qordia-policy` (E2), `qordia-audit` (E4), `qordia-theme` (E5). Each defines its ports and ships fakes.
- **New ports:** `PolicySource` (E2), `AuditSink` and `Telemetry` (E4), `ThemeSource` (E5).
- **One HTTP client builder** for proxies, CAs and mTLS (E3), reused by every adapter that makes network calls.
- **Zero compile still holds.** Policy, themes, storage providers and customisation are data, config or Node packages. Nothing in an E milestone needs an app developer to install Rust.
- An E milestone may change code that earlier milestones wrote, but never their acceptance checks: those must still pass.

## M0: Repository scaffold, quality gates and CI (about 3 to 4 days)

**Goal:** an empty monorepo with the full crate and package layout, every quality gate wired up, and a "hello" Tauri window building on Windows and macOS in CI.

Tasks:
- Set up a pnpm workspace and a Cargo workspace with every crate and package from CLAUDE.md as a stub, each with a one-line purpose in its README or `lib.rs` doc comment.
- Add workspace lints and `clippy.toml` exactly as in Part B, plus `#![forbid(unsafe_code)]` everywhere.
- Add `xtask` with `check` (fmt, clippy, cargo-deny, cargo-machete, file-length check, dependency-direction check, jscpd, tests, coverage thresholds) and `codegen` (schemas to Rust and TS types).
- Make the dependency-direction check fail if, for example, `qordia-fdc3` depends on `tauri`, `tokio` or any adapter crate.
- `qordia-core`: typed id newtype helper, bounded queue, `Clock` and `IdGen` ports with fakes, the error model, and `limits.rs`.
- `apps/shell`: a minimal Tauri 2 composition root that opens one window.
- GitHub Actions on windows-latest and macos-latest: install, `cargo xtask check`, `pnpm lint`, `pnpm test`, and `tauri build --debug`.
- A CI job uploads the runtime binary for each OS as a build artifact, so the distribution pipeline (M9) and the CLI (M8) have something to fetch from day one.
- Add Changesets, `.editorconfig`, `.env.example`, `docs/adr/0001-architecture.md` (hexagonal, crate layout, Power of 10), and an MIT or Apache-2.0 LICENSE (ask me which).

Acceptance:
- [ ] `pnpm dev` opens a window locally.
- [ ] CI is green on Windows and macOS.
- [ ] A deliberate `unwrap()` in a domain crate, a 61-line function, a copied 10-line block, and a `tauri` import in `qordia-fdc3` each fail `cargo xtask check` (prove it, then revert).

Prompt:
```
Read CLAUDE.md, docs/ENGINEERING_STANDARDS.md and docs/BUILD_PLAN.md. Do milestone M0 only. First propose the full file tree, the crate dependency graph, the xtask check steps and the CI workflow, and wait for my OK. Then implement it. Prove each quality gate fails on a deliberate violation, then revert the violation. Ask me which licence to use before adding one.
```

## M1: Manifest, window registry and app launching (about 1 week)

**Goal:** the runtime reads a `qordia.json` manifest and launches each app in its own window, with logic in domain crates and Tauri only in the adapter.

Tasks:
- Write `schemas/platform-manifest.v1.json`, covering platform info, apps (FDC3 AppD v2 fields plus `window`, `permissions` and `auth.scopes`), workspaces, modules, auth and state. Run `cargo xtask codegen` to generate the types.
- Manifest parsing goes in `qordia-types` (generated) plus a validation function. Errors give the JSON path and a fix hint. Add a fuzz target.
- `qordia-windows`: the registry state machine (instance id, appId, lifecycle) and the `WindowHost` port, with a fake.
- `qordia-permissions`: map manifest permissions to a capability decision (pure).
- `qordia-adapter-tauri`: implement `WindowHost` and generate a per-app Tauri capability from the permission decision.
- `qordia-runtime`: the `LaunchApp` and `CloseApp` command handlers, emitting `app.launched` and `app.closed`.
- Add a single-instance plugin and a tray menu with Quit and Show launcher, wired in the shell.
- The runtime takes its manifest at start-up: `--manifest <path|url>`, the `qordia://launch?manifest=<url>` protocol handler, or a `qordia.json` next to the binary. Nothing about apps, branding or permissions is compiled in.
- Apps are either a URL (remote or localhost) or a static web bundle folder referenced from the manifest and served by the runtime over a custom protocol.

Acceptance:
- [x] `examples/qordia.json` with 2 apps opens 2 windows.
- [x] The same runtime binary, unchanged, runs two different manifests with different apps and branding.
- [x] An app given as a static bundle folder (no dev server) loads and works.
- [x] A bad manifest prints an error naming the field and the fix.
- [x] A remote app cannot call any IPC command outside its capability (test it).
- [x] `qordia-windows` and `qordia-permissions` are tested with fakes only, with no Tauri in their dependency tree.

Prompt:
```
Do milestone M1. First show me schemas/platform-manifest.v1.json and the WindowHost port trait, and wait for my OK. Reuse FDC3 AppD v2 field names. Keep all decisions in domain crates; the Tauri adapter only translates.
```

## M2: FDC3 desktop agent and SDK injection (about 2 to 3 weeks)

**Goal:** apps talk through standard `window.fdc3`, the FINOS conformance tests pass, and there is exactly one agent implementation.

Tasks:
- Define the IPC messages in `schemas/ipc/` and generate `qordia-types` and `@qordia/protocol` from them.
- `qordia-fdc3` (pure, with a `Transport` port) implements:
  - user channels with the default 8 FDC3 colours, `joinUserChannel`, `getCurrentChannel` and `leaveCurrentChannel`
  - `broadcast` and `addContextListener`, with type filtering
  - app channels (`getOrCreateChannel`) and private channels
  - `raiseIntent`, `raiseIntentForContext`, `addIntentListener`, `findIntent`, `findIntentsByContext` and `IntentResult` handling
  - `open`, `findInstances`, `getInfo` and `getAppMetadata`
- Model routing as a pure function: `(state, message) -> (state, outgoing messages)`. Enforce the caps from `limits.rs` (payload size, listeners, pending intents).
- App identity comes from the window registry, never from the message.
- `qordia-adapter-tauri` implements `Transport` with Tauri `invoke` and `Channel`.
- `@qordia/protocol` is the one IPC client. `@qordia/sdk-fdc3` maps `window.fdc3` onto it and fires `fdc3Ready`.
- `@qordia/testing`: build `qordia-fdc3` to WASM behind an in-memory transport. If that proves impractical, write an ADR, and use the conformance suite to keep the two in sync.
- Include a minimal built-in intent resolver window. It becomes a module in M6.
- Wire the FINOS FDC3 conformance suite into `pnpm conformance` and CI.

Acceptance:
- [x] The blotter broadcasts `fdc3.instrument` and the chart updates.
- [x] `raiseIntent('ViewChart')` with 2 handlers shows the resolver.
- [x] The FDC3 2.2 conformance tests pass. Any failures are listed in docs/conformance.md with reasons.
- [x] Property tests cover routing (no message is delivered to an app outside its channel) and every cap has a boundary test.

Prompt:
```
Do milestone M2. First list every FDC3 2.2 API method and how each maps to an IPC message and a qordia-fdc3 function, and show me the Transport port. Wait for my OK. Keep qordia-fdc3 pure (no Tauri, no tokio). Then try compiling it to WASM for @qordia/testing so we have one agent implementation.
```

## M3: Platform SDK and React hooks (about 1 week)

**Goal:** a clean, typed `@qordia/platform` API plus React hooks, all on top of `@qordia/protocol`.

Tasks:
- `windows`: open, close, move, resize, focus, list and onEvent.
- `events`: subscribe to platform events.
- `app`: getManifest. `onSaveState` and `getSavedState` come with workspaces in M5.
- `@qordia/react`: `useFdc3Context(type)`, `useIntentListener(intent, handler)`, `useUserChannel()` and `useWindow()`. Hooks contain no logic beyond subscribing and unsubscribing.
- Map errors onto the one public error model from `qordia-types`.
- Generate API reference docs with TypeDoc.

Acceptance:
- [x] The example apps use only the public SDK.
- [x] 90% or more of the SDK has unit test coverage against `@qordia/testing`.
- [x] jscpd reports no duplication between packages.

Prompt:
```
Do milestone M3. Design the public API surface as .d.ts first and show me before implementing. Keep names short and consistent, every method async, and errors typed. No package may talk to Tauri except @qordia/protocol.
```

## M4: Authentication (about 2 weeks)

**Goal:** single sign-on through OIDC, with a token broker that hands apps scoped tokens.

Tasks:
- `qordia-auth` (pure) holds the session state machine (signed out, signing in, active, refreshing, locked, expired), scope checks against the manifest, the refresh schedule and session policy. It defines the `SecretStore` and `IdpClient` ports.
- `qordia-adapter-http` implements `IdpClient`: OIDC discovery, the authorization code flow plus PKCE, and token refresh. Use timeouts and bounded retries from `qordia-core`.
- `qordia-adapter-keyring` implements `SecretStore`. The refresh token lives only there.
- The shell handles the redirect by custom-scheme deep link (`tauri-plugin-deep-link`) and by localhost loopback (RFC 8252).
- Issuer discovery means Entra ID, Okta, Ping, Auth0 and Keycloak all work through config alone.
- SDK: `auth.getToken`, `auth.getUser`, `auth.signOut`, `auth.onSignOut` and `auth.onSessionChange`.
- Session policies: idle lock, forced re-auth, sign-out broadcast to every window, and a maximum session length from the manifest.
- Dev mode: `qordia dev` starts a local mock OIDC provider with test users (a maintained Rust or Node mock).
- Add a tracing redaction layer so tokens can never be logged.
- Write threat-model notes in docs/security/auth.md.

Acceptance:
- [x] Sign-in works against the mock provider and against one real tenant (Entra ID or Okta dev).
- [x] An app asking for an undeclared scope gets a typed `PermissionDenied` error.
- [x] No refresh token appears in any webview storage, IPC payload or log (add a test).
- [x] Sign-out closes or locks every app window.
- [x] The session state machine has property tests, and no illegal transition compiles.

Prompt:
```
Do milestone M4 (authentication). Begin with docs/security/auth.md and the qordia-auth ports and session state machine. Wait for my OK, then implement. Use well-maintained crates only and explain each choice.
```

## E1: FDC3 3.0 upgrade (run now, between M4 and M5; about 1.5 to 2 weeks)

**Goal:** move the finished M2 agent and SDK from FDC3 2.2 to FDC3 3.0 now, before M5 (workspaces), M6 (modules) and M7 (bridge and Node SDK) build on them. Those milestones are then built on 3.0 from the start, with nothing to migrate later.

FDC3 3.0 was released on 26 Oct 2026.

### Decision: 3.0 only, no 2.2 support kept (recommended)

Do not keep a 2.2 agent, a 2.2 API facade or a 2.2 conformance gate.

- **Nobody runs Qordia yet.** The only code calling `window.fdc3` is our own examples and modules, and this milestone updates them.
- **3.0 is mostly additive.** A 2.x app that only uses non-deprecated APIs should need few or no changes. What breaks is the functions deprecated since 2.0 and removed in 3.0, and code that relied on the old handler metadata shape.
- **A facade costs forever.** It is a second API surface to test and document, and a second conformance run in CI.
- **It can come back on demand.** If a pilot customer brings 2.x apps that call removed functions, E10 adds an optional `@qordia/fdc3-compat-2` package. The SDK split in this milestone leaves the hook for it, so dropping 2.2 now is reversible.

This changes one product promise: "`window.fdc3` is pure FDC3 2.2, and existing FDC3 apps must run unchanged" becomes "`window.fdc3` is pure FDC3 3.0. FDC3 3.0 apps, and 2.x apps that use no APIs removed in 3.0, run unchanged." `CLAUDE.md` already carries the new promise (updated on 3 Dec 2026), and E1 writes `docs/adr/0006-fdc3-3.md` to record the decision.

### Reference: what FDC3 3.0 changes

From the v3.0 release notes and the FINOS 3.0 blog post. Items marked *verify* should be checked against the spec during the design step of this milestone.

**Context metadata (biggest change)**
- `ContextMetadata` replaces the optional `OriginatingAppMetadata` and is passed to every `ContextHandler` and `IntentHandler`.
- The agent MUST set `source` and `timestamp`. `traceId` is required. The agent MUST forward app-supplied `traceId`, `signature`, `antiReplay` and `custom` unchanged.
- New optional `metadata` argument (`AppProvidableContextMetadata`) on `broadcast`, `open`, `raiseIntent` and `raiseIntentForContext`. On the wire it must be omitted when absent, never sent as `{}`.
- New `Channel.getCurrentContextWithMetadata()`, the `ContextWithMetadata` type, and `IntentResolution.getResultMetadata()`. An `IntentHandler` may return `ContextWithMetadata`.
- `getCurrentContextResponse` invariant: context and metadata are both present or both null.

**Channels**
- `Channel.clearContext()`, the `contextCleared` event (with `channelId` in its details), and DACP `clearContextRequest`, `clearContextResponse` and `contextClearedEvent`. `getCurrentContext` returns null for a cleared type.
- `addContextListener` accepts an array of context types. An empty array or non-string element rejects with `ChannelError.InvalidArguments`.
- Clarified ordering of `userChannelChanged` after `joinUserChannel`, and of `PrivateChannel.disconnect()` events.

**Intents and apps**
- `newInstance` option on `raiseIntent` and `raiseIntentForContext`: `true` forces a new instance; `false` requires an existing one, else `ResolveError.TargetInstanceUnavailable`.
- `raiseIntent` context is optional; the agent substitutes `fdc3.nothing`.
- `addIntentListener` rejects with `ResolveError.IntentListenerConflict` for an unfiltered listener or overlapping context types.
- New `fdc3.close()` with DACP `closeRequest` and `closeResponse`, and a `CloseError` enum.
- `fdc3.open` always waits for FDC3 initialisation; a non-FDC3 app rejects with `OpenError.ApiTimeout`.
- New `StartPayment` intent and `fdc3.payment` context; `classification` on `fdc3.instrument`.

**App Directory**
- AppD v1 routes and schemas removed. Records gain an `fdc3Version` semver range. *Verify* whether `name` and `customConfig` are removed or only deprecated on `BaseApplication`.

**Removed**
- API functions deprecated across 2.0 to 2.2 are removed (#1928). *Verify the exact list.* It most likely covers the old channel names (`getSystemChannels`, `joinChannel`), the string-name forms of `open` and `raiseIntent` targets, the single-argument `addContextListener(handler)`, and the 2.2-deprecated `PrivateChannel.onAddContextListener`, `onUnsubscribe` and `onDisconnect`.

**Experimental (do not build into the agent core)**
- Security and Identity: signed contexts (detached JWS in `signature` plus `antiReplay`), encrypted payloads (JWE), symmetric key exchange, the `GetUser` intent and `fdc3.security.*` contexts, and the `@finos/fdc3-security` library. The trust model treats the Desktop Agent as an untrusted intermediary that only forwards security metadata unchanged.
- Agent Bridging 3.0 is still marked experimental.

**Tooling**
- `@finos/fdc3` and `@finos/fdc3-schema` export the DACP and WCP message types (`BrowserTypes`, `BrowserTypesValidation`, and the Bridging equivalents).
- Versioned conformance runners per spec version, with new tests such as `ACClearContext1/2`, `UCClearContext1/2`, `fdc3.intentListenerConflict` and the `RaiseIntent…Instance…` set.
- Node 22 or later is required by the FDC3 packages.
- Expected in 3.1, not 3.0: a Java binding and a WebSocket Connection Protocol.

### Tasks

1. **Report first.** List what M2 built: hand-written or vendored message schemas, where context metadata is created, every deprecated or removed FDC3 call in our code, and which conformance tests run today.
2. **Vendor the FINOS 3.0 schemas.** Copy the `@finos/fdc3-schema` 3.0.x JSON Schemas into `schemas/ipc/fdc3/` at a pinned version with a checksum, and replace any hand-written FDC3 message schemas. Qordia's own platform messages move to `schemas/ipc/qordia/`. Regenerate Rust and TS types.
3. **One codec.** All mapping between wire messages and domain types lives in one module, used by the Tauri transport now and by the bridge transport in M7.
4. **Agent features in `qordia-fdc3`:** `ContextMetadata` on every delivery; the optional `metadata` argument on `broadcast`, `open`, `raiseIntent` and `raiseIntentForContext`; `getCurrentContextWithMetadata` and `getResultMetadata`; `clearContext` and the `contextCleared` event; array context listeners; `newInstance`; optional `raiseIntent` context; intent listener conflict rules; and `close`. Routing stays one pure function `(state, message) -> (state, outgoing)`.
5. **Metadata rules.** A `DeliveryMetadata` value in `qordia-fdc3` fills `ContextMetadata`: `source` from the window registry (never from the message), `timestamp` from the `Clock` port, and a `traceId` from the `IdGen` port when the app supplies none (*verify* in the spec). App-supplied `traceId`, `signature`, `antiReplay` and `custom` are forwarded byte-for-byte.
6. **Remove the removed APIs.** Take out every function 3.0 removed from the agent and SDK. Update examples, templates and docs. Add an eslint rule that bans the removed names in first-party code.
7. **SDK.** Split `@qordia/sdk-fdc3` into `core/` (calls `@qordia/protocol`) and `api/v3.ts` (builds `window.fdc3`), so a compat package can add another API shape later without touching `core/`. `getInfo()` reports 3.0. `@qordia/react`: `useFdc3Context` returns `{ context, metadata }`; add `useClearContext()`.
8. **Testing agent.** Rebuild the WASM `qordia-fdc3` behind `@qordia/testing` for 3.0.
9. **Caps.** Metadata counts toward the 1 MiB payload cap. Add caps for the number of types in one `addContextListener` array and for pending `close` requests, each with a boundary test.
10. **Manifest.** App records follow AppD 3.0, including the `fdc3Version` range. *Verify* whether `name` and `customConfig` were removed or only deprecated on `BaseApplication`, and keep the manifest backward compatible for existing `qordia.json` files.
11. **Conformance.** The FINOS 3.0 conformance runner replaces the 2.2 runner in `pnpm conformance` and CI.
12. **Node 22 or later** for every package and the CLI, since the FDC3 3.0 packages require it.
13. **Experimental parts stay out.** Do not build the Security and Identity features (signing, encryption, `GetUser`) into the agent. The agent only forwards their metadata unchanged. Helpers on `@finos/fdc3-security` can come later.
14. **Docs:** "FDC3 3.0 in Qordia", including what changed for app developers coming from 2.x.

### Acceptance
- [x] FDC3 3.0 conformance passes over Tauri IPC. Any failures are listed in `docs/conformance.md` with reasons.
- [x] FDC3 message types are generated from the vendored, checksummed FINOS schemas; none are hand-written.
- [x] Every delivered context carries `ContextMetadata`. A spoofed `source` in an incoming message is ignored (test it).
- [x] `signature`, `antiReplay` and `custom` are forwarded unchanged (property test).
- [x] `clearContext` fires `contextCleared` only to listeners on that channel.
- [x] Intent listener conflicts reject with `IntentListenerConflict`; `newInstance: false` with no running instance rejects with `TargetInstanceUnavailable`.
- [x] Every new cap has a boundary test.
- [x] The blotter and chart examples work on 3.0, and the eslint rule fails on a removed FDC3 call (prove it, then revert).
- [x] M0 to M4 acceptance checks and `cargo xtask check` still pass.

### Prompt
```
Do enterprise milestone E1 (FDC3 3.0 upgrade) from docs/BUILD_PLAN.md. It runs between M4 and M5. We are dropping FDC3 2.2 support: there is no 2.2 agent, facade or conformance gate.
First, without changing code:
1) report what M2 built (schemas, where metadata is created, every deprecated or removed FDC3 call in our code, current conformance results);
2) list every FDC3 3.0 API method and DACP message that is new, changed or removed versus 2.2 (check the FINOS v3.0 release notes and spec), and the qordia-fdc3 and SDK change for each;
3) show the plan for vendoring @finos/fdc3-schema 3.0 into schemas/ipc/fdc3/, the codec module, the DeliveryMetadata rules and the sdk-fdc3 core/ and api/v3.ts split;
4) draft docs/adr/0006-fdc3-3.md (0006 is the next free ADR number). CLAUDE.md already targets FDC3 3.0; do not edit it or docs/BUILD_PLAN.md.
Wait for my OK. Then implement. Keep qordia-fdc3 pure (no Tauri, no tokio), rebuild it to WASM for @qordia/testing, and switch pnpm conformance and CI to the FDC3 3.0 runner. Do not build the experimental Security and Identity features.
```

### Later main-plan milestones

Run M5 to M8 with their original prompts. The "FDC3 3.0 in later milestones" section of `CLAUDE.md` tells Claude Code what changes for each of them (workspace metadata in M5, resolver rules in M6, the bridge and Node SDK in M7, templates in M8).

## E8: Security response, support and LTS (no dependency; start now)

Mostly process and documents, so it can run alongside any milestone.

Tasks:
- `SECURITY.md` with a security contact and disclosure policy, GitHub private vulnerability reporting, security advisories with CVE IDs, and fix targets (proposal: critical 7 days, high 30 days, medium next minor release).
- ADR `docs/adr/NNNN-versioning-and-support.md`, using the next free number in docs/adr/: semver for runtime and packages, an LTS line every 12 months with 18 months of security fixes (proposal), manifest schema compatibility rules, and a 2-release deprecation window. Never promise longer than Tauri, Rust and WebView2 support allows.
- LTS branch and backport process (once M9 releases exist). Publish the support matrix on the docs site.
- EU Cyber Resilience Act readiness runbook. Reporting has applied since 11 Sept 2026: a 24-hour early warning and a 72-hour notification for actively exploited vulnerabilities. The wider duties, including a stated support period, apply from 11 Dec 2027.
- Whole-platform threat model in `docs/security/threat-model.md`, extending the M4 auth notes, reviewed at the end of every milestone.
- A third-party penetration test before GA.

Acceptance:
- [ ] A test advisory runs end to end in a private fork: report, fix, CVE request, release, advisory published.
- [ ] The support matrix page lists every supported runtime line with its end date.

## E2: Machine policy, trusted manifests and modules (needs M3; module checks need M6; about 1.5 weeks)

**Goal:** IT can lock down what users run through GPO, Intune or Jamf, and a `qordia://` link can no longer launch an untrusted manifest.

Design:
- New domain crate `qordia-policy` (pure). It owns the policy schema, the precedence rule and decisions such as "is this manifest origin allowed".
- Precedence, highest first: **machine policy** > **user policy** (both from GPO or MDM) > **signed manifest** > **user settings**. A lower level can only narrow what a higher level allows.
- `PolicySource` port with adapters: Windows registry (`HKLM\Software\Policies\Qordia`, `HKCU\…`), macOS managed preferences (`/Library/Managed Preferences/app.qordia.desktop.plist`), Linux `/etc/qordia/policy.json`, and a fake.
- First policy keys: `AllowedManifestUrls`, `ManifestSigningKeys`, `RequireSignedManifest`, `AllowedRuntimeVersions`, `AllowedModuleRegistries`, `AllowedModules`, `DevToolsEnabled`, `UpdateMode` (`self`, `managed`, `off`), `UpdateChannel`, `UpdateMirrorUrl`, `TelemetryMode`, `TelemetryEndpoint`, `AuditSinks`, `BridgeEnabled`, `ProxyMode`, `CustomCAs`, `LockedSettings` (E5) and `DataProtection.*` (E6).
- Manifest trust: accepted only from a place in `AllowedManifestUrls`, or with a detached signature (JWS) from a key in `ManifestSigningKeys`. With no policy at all (developer machines), any manifest opens with an "unmanaged" banner.
- Module, extension and theme trust (after M6): entries must pin an exact version and an integrity hash (`sha512-…`, the npm format). The module host refuses a hash mismatch or a registry outside `AllowedModuleRegistries`.
- `schemas/policy.v1.json` is the single source of truth. Codegen produces ADMX/ADML templates and a macOS `.mobileconfig` sample from it.
- CLI: `qordia manifest sign` and `qordia validate --policy <file>`.
- **From E12 (tracked TODO):** policy sets and locks `state.local.mode`, which gains `off` (no local store at all), and locks the `state.remote` URLs so users cannot redirect their data. Done in E2 as `StateLocalMode` (`cache` or `memory`) and `AllowedStateServices`; `off` moves to E6.
- **Found in the E2 review (from M6):** a package planted in a `node_modules` folder above a local desk can run in place of the runtime's own copy. Moved to E6, which tracks it.

Acceptance:
- [x] With `RequireSignedManifest`, an unsigned or wrongly signed manifest is refused with a clear error; a signed one opens.
- [x] A `qordia://` link to a non-allowed origin is refused.
- [x] A user setting cannot re-enable dev tools that machine policy disabled (property test on precedence).
- [x] The generated ADMX template imports into the Group Policy editor. Imported by hand on Windows 11 (8 Dec 2026). With "Open only signed desks" set there, the real runtime refused an unsigned desk and opened it once signed by `qordia manifest sign`. `cargo xtask check codegen` checks the files against Microsoft's ADMX schemas.
- [x] After M6: a module with a changed tarball fails to load.

Left open when E2 was done (8 Dec 2026): what M7, M8 and E3 to E7 track as "From E2" TODOs, and the planted-package hole, which E6 tracks. `AllowedManifestOrigins` became `AllowedManifestUrls`, as it holds folders and file URLs too.

Prompt:
```
Do enterprise milestone E2 (policy). First show me schemas/policy.v1.json, the qordia-policy decision API, the precedence rule and the PolicySource port. Wait for my OK. Then build the adapters, manifest trust checks, qordia manifest sign, and the ADMX and mobileconfig generators from the schema. If M6 is done, add module integrity checks; otherwise leave a tracked TODO in docs/BUILD_PLAN.md.
```

## E3: Corporate network and identity (needs M4, about 1.5 to 2 weeks)

**Goal:** the runtime works behind authenticated proxies with TLS inspection, and sign-in passes Entra Conditional Access.

Tasks:
- One HTTP client builder used by every adapter that makes network calls (IdP, state, updater, module fetch, telemetry): system proxy, PAC files, authenticated proxies (NTLM and Kerberos through the OS), custom root CAs from the OS store plus policy `CustomCAs`, and client certificates for mTLS (moved here from Part D).
- Document how WebView2 and WKWebView pick up proxy and certificate settings.
- Entra Conditional Access spike first: test the M4 loopback OIDC flow against a tenant with a device-compliance policy. If it fails, add an `IdpClient` adapter using the Windows Web Account Manager broker (WAM) and the macOS Enterprise SSO extension. Research did not confirm this either way, so the spike decides.
- Windows integrated sign-in (Kerberos) for on-premises IdPs (moved here from Part D).
- Map IdP group claims to Qordia roles (used by E6).
- Offline grace period: a locked but usable session for a policy-set time when the IdP is unreachable.
- **From E2 (tracked TODO):** a pinned module whose `.tgz` is on a registry that needs sign-in, as most corporate ones do: send the registry's token, kept by the `SecretStore`, never written in the manifest. The policy keys `ProxyMode` and `CustomCAs` arrive here.

Acceptance:
- [x] Sign-in and state sync work through an authenticated proxy doing TLS inspection with a private CA (mitmproxy in CI).
- [x] mTLS to the state server works with a certificate from the OS store.
- [ ] Sign-in passes an Entra policy that requires a compliant device (manual test, written up in docs).

Left open when E3's code was done (9 Dec 2026): the Entra run above, which needs a tenant with Intune and a compliant VM (the steps are in `docs/security/auth.md`), deferred until a customer needs Conditional Access, so E3 counts as done without it; macOS, which M9 runs; and what E4, E6, M8 and M9 track as "From E3" TODOs. Changed from the tasks: no `ProxyMode` key, as the runtime follows the computer's proxy settings, which IT already sets; past `OfflineGraceMinutes` the session ends rather than locks, and within it the desk works as usual; Kerberos to an on-premises provider happens in the browser the desk opens (`docs/network.md`); proxy sign-in with Kerberos or NTLM is Windows only. The proxy and mTLS checks passed on Windows with `pnpm test:network`. In CI the proxy checks pass too, and so does the one that trusts the proxy's CA from the computer's store without `CustomCAs`, but the Windows runner's logon cannot hold a key in the user's store, so the checks with a client certificate, and the proxy that signs the Windows user in, run only on a computer where it can, such as a developer's.

Prompt:
```
Do enterprise milestone E3. Start with the Entra Conditional Access spike and report the result before anything else. Then show me the shared HTTP client builder design and wait for my OK. Every adapter that makes network calls must use it; do not add a second one.
```

## E4: Audit, telemetry and diagnostics (needs M4, about 2 to 3 weeks)

**Goal:** IT and security teams can see what Qordia does, feed it into their SIEM and monitoring tools, and collect diagnostics, without data going to us.

Design:
- New domain crate `qordia-audit` (pure): the audit event schema (`schemas/audit-event.v1.json`), event builders and redaction rules. `AuditSink` port with adapters for a rotating JSON-lines file, syslog (RFC 5424), OTLP logs, and HTTP (for Splunk HEC and similar).
- First audit events: `auth.signIn`, `auth.signOut`, `auth.sessionLocked`, `permission.denied`, `app.launched`, `app.closed`, `module.loaded`, `module.rejected`, `manifest.rejected`, `policy.applied`, `bridge.connected`, `bridge.rejected`, `workspace.published`, `update.applied`, `update.rejected`. Each has time, user, machine, app identity and outcome, and never a token or context payload. Later milestones add their events to the same schema.
- Each record carries a hash of the previous one, so edits to a local log are detectable (`qordia audit verify`).
- `Telemetry` port with an OpenTelemetry adapter (OTLP over HTTP). Traces: a span per FDC3 broadcast, intent and open, keyed by the FDC3 `traceId` from E1; app launch timing; IPC latency. Metrics: windows, apps, memory and CPU per webview, queue depths against caps. Off by default; enabled and pointed at an endpoint by policy.
- Crash reporting: minidumps for runtime and webview crashes, kept locally and uploaded only to a policy-set endpoint.
- `qordia diagnostics`: one zip with logs, versions, policy, a redacted manifest and recent audit records.
- Optional fleet heartbeat (policy): runtime version, WebView2 version, OS and update ring.
- **From E12 (tracked TODO):** `@qordia/storage-server` and the Rust state service emit audit events for document writes, deletes and refusals, with the user and the place but never the document.
- **From E2 (tracked TODO):** the policy keys `TelemetryMode`, `TelemetryEndpoint` and `AuditSinks` go in `schemas/policy.v1.json`, so the ADMX and the profile carry them.
- **From E3 (tracked TODO):** the HTTP audit sink, the OTLP exporter, the crash upload and the heartbeat make their requests through `Network` in `qordia-adapter-http` (ADR 0012), so they follow the computer's proxies, `CustomCAs` and client certificates. No second HTTP client.

Acceptance:
- [x] Each audit event type is emitted by a test and appears in the file, syslog and OTLP sinks.
- [x] No token or context payload appears in any audit record or telemetry (test it).
- [x] Editing one line in the audit file is caught by `qordia audit verify`.
- [x] In Jaeger, a broadcast from the blotter to the chart shows as one trace across both apps.
- [x] With telemetry off by policy, nothing is sent to any telemetry endpoint.

Left open when E4 was done (10 Dec 2026): the emitters of `bridge.*` (M7), `workspace.published` (E6) and `update.*` (M9), whose events are in the schema and pass every sink's test already; memory and processor time per webview (E9); the heartbeat's update ring (E7); `qordia diagnostics` in the CLI (M8); and macOS (M9), each tracked there. Changed from the design: a failure's record has the platform's error `code` and a redacted, shortened `reason`. The storage services write unsealed records on stdout, so `qordia audit verify` is for the runtime's files only. They record no reads, and a refusal by the state service's router, before its handlers run (such as a path that is not UTF-8), is not recorded. Telemetry goes out through our own OTLP requests over `Network`, not the OpenTelemetry SDK. An `otlp+https` entry in `AuditSinks` gets audit records with telemetry off, as audit and telemetry are set apart. Crash dumps are sent as a desk next starts, in Crashpad's form, and WebView2 keeps its dumps for the desk rather than sending them to Microsoft; a panic leaves no dump. `--diagnostics` with no stderr says where the zip is in a dialog, which waits. The first check runs as two Rust tests, the file's in `qordia-adapter-audit` and syslog's and OTLP's in `qordia-adapter-http`, plus `pnpm test:audit` with the real runtime; the third, on the run the Rust tests seal, in `@qordia/cli`'s tests, while every tool verifies the runtime's own files.

Prompt:
```
Do enterprise milestone E4. First show me schemas/audit-event.v1.json, the qordia-audit API, the AuditSink and Telemetry ports and the redaction rules. Wait for my OK. Then build the sinks, the OTel adapter, crash reporting and qordia diagnostics. Reuse the M4 redaction layer; do not write a second one.
```

## M5: State and layout management, with central storage (about 3 weeks)

**Goal:** workspaces (layouts plus app state) and shared live state, stored locally first and synced to an optional central state service, with one shared conflict policy.

Tasks:
- Schemas: write `schemas/workspace.v1.json`, covering windows, bounds, monitor id, app instances, channel membership and per-app state. Every snapshot carries `schemaVersion`.
- `qordia-workspace` (pure) owns:
  - snapshot building
  - forward migrations, as a list of pure functions, one per version
  - the conflict policy (default: newer revision wins for layouts, per-key last-writer-wins for state)
  - the startup lookup order (user's last session, then user default, then team default, then platform default)
  - the `StateStore` port
- `qordia-windows` owns monitor clamping. Reuse it on restore, and never re-implement geometry.
- Layouts API: `workspaces.save(name)`, `restore(name)`, `list()`, `delete(name)` and `setDefault(name)`, plus autosave every N seconds and restore of the last session at startup.
- App state: `app.onSaveState(() => state)` is captured into the snapshot, and `app.getSavedState()` returns it on restore.
- Shared live state: `state.get/set/delete/subscribe(key, { scope })` with the scopes `app`, `user`, `team` (read-only for users) and `machine`. Keys marked `sensitive` never leave the machine.
- `qordia-adapter-sqlite` implements a local `StateStore`.
- `qordia-adapter-http` implements a remote `StateStore`:
  - HTTPS with the bearer token from the M4 broker
  - ETag / If-Match optimistic concurrency
  - a bounded offline queue with retry
  - an optional SSE or WebSocket stream for live updates
- `services/state-server` (axum plus Postgres) reuses `qordia-types` and `qordia-workspace`. It has an OpenAPI 3.1 spec in `schemas/state-api.yaml`, per-user isolation, size limits from `limits.rs`, and a Dockerfile and docker-compose. `qordia dev --state-server` starts it.
- Manifest: a `state` section with `local.autosaveSeconds`, `remote.url`, `remote.live` and `defaults.workspace`.

Acceptance:
- [x] Save, quit, relaunch and restore reproduces the windows, channels and app state.
- [x] A layout saved on machine A restores on machine B for the same user.
- [x] Two writers on the same layout produce a conflict that resolves per policy, with property tests on the policy.
- [x] Offline edits sync once the server is reachable again, and the offline queue respects its cap.
- [x] Unplugging a monitor never places a window off-screen.
- [x] A `sensitive` key never appears in server requests (test it).
- [x] The client and the server use the same `qordia-workspace` code (jscpd and dependency check prove no copy).

Phase 2 (not in this milestone): admin publishing of team layouts, layout locking, version history and rollback, and an audit trail UI.

Prompt:
```
Do milestone M5 (state and layout management). First show me: the workspace snapshot schema, the StateStore port, the migration design, state-api.yaml and the conflict policy. Wait for my OK. Then build qordia-workspace, then the SQLite adapter, then the HTTP adapter, then the reference server reusing the same domain crate.
```

## E12: Pluggable storage with no Rust (needs M5; about 2 to 3 weeks)

**Goal:** a company can keep layouts, window positions, app state and settings in its own database or its own API, without writing Rust. The desktop never holds database credentials and never connects to a database.

### Where storage stands in the main plan

- M5 defines a workspace snapshot (`schemas/workspace.v1.json`): windows, bounds, monitor id, app instances, channel membership and per-app state, with a `schemaVersion`.
- Snapshots and shared state go through the Rust `StateStore` port. The adapters are SQLite (local, on the user's machine) and HTTP (remote, the `state-api.yaml` contract with ETag concurrency, an offline queue and optional live updates).
- The remote side is a reference server (axum and Postgres) that reuses the Rust `qordia-workspace` crate.
- The gap: a new backend needs either a Rust adapter (which means a custom runtime) or a server that re-implements the Rust conflict and migration rules. There is no TypeScript or Node way to plug in storage, and no ready-made connectors for other databases.

### Design: the desktop only talks HTTPS; databases plug in on the server

```
Desktop runtime (no DB credentials)
  └─ HTTPS + user's SSO access token (from the M4 token broker)
       └─ Storage service (customer-hosted)
            ├─ Option A: @qordia/storage-server + a provider package  → their database
            └─ Option B: their own API implementing the Qordia Storage Protocol
```

1. **The desktop never connects to a database.** The runtime has one remote storage client, the existing HTTP `StateStore` adapter. It authenticates with the signed-in user's access token from the M4 broker, scoped to a `qordia.state` audience. There is no database driver, connection string or secret in the runtime, the manifest or any webview. Database credentials exist only on the server, in its own secret store (environment variables, Key Vault, AWS Secrets Manager, Kubernetes secrets, or a managed identity).
2. **The server is a thin, "dumb" store.** Conflict resolution and schema migrations move to the client side, in `qordia-workspace`, which the runtime already has. The server only needs a compare-and-swap: store a document under a key, return an ETag, and refuse a write whose `If-Match` is stale. That is what makes a storage server easy to write in any language.
3. **Qordia Storage Protocol.** `state-api.yaml` becomes a stable, versioned contract (`/v1`). The required core:
   - `GET /v1/{scope}/{kind}/{key}` returns the document and its ETag
   - `PUT /v1/{scope}/{kind}/{key}` with `If-Match` (or `If-None-Match: *` to create) returns the new ETag, or `412` on a conflict
   - `DELETE` with `If-Match`
   - `GET /v1/{scope}/{kind}?cursor=` lists keys with paging
   - optional `GET /v1/events` (server-sent events) for live updates, advertised in `GET /v1/capabilities`
   - `scope` is `user`, `team` or `machine`; `kind` is `workspace`, `state`, `settings` or `theme`.
   The server works out the user and tenant from the token, never from the URL, so one user cannot read another user's data by changing a path.
4. **Option A: Node storage server plus provider packages (the default).** `@qordia/storage-server` is a ready-made Node service, also published as a Docker image. It does everything except the database: HTTPS, JWT validation against the IdP's JWKS, user and tenant isolation, role checks for `team` scope (E6), size limits from `limits.rs` (shared through the generated schemas), schema validation, ETags, audit events (E4) and live updates. A provider is a small TypeScript interface:
   ```ts
   interface StorageProvider {
     get(ns: Namespace, key: string): Promise<{ value: unknown; etag: string } | null>;
     put(ns: Namespace, key: string, value: unknown, ifMatch: string | null): Promise<{ etag: string } | Conflict>;
     delete(ns: Namespace, key: string, ifMatch: string): Promise<true | Conflict>;
     list(ns: Namespace, cursor?: string): Promise<{ keys: string[]; cursor?: string }>;
     watch?(ns: Namespace, onChange: (key: string) => void): () => void;
   }
   ```
   `Namespace` carries tenant, user (or team) and kind, filled in by the server, so a provider cannot forget isolation.
5. **Ready-made providers (npm packages, config only):** `@qordia/storage-postgres`, `@qordia/storage-sqlserver`, `@qordia/storage-mysql`, `@qordia/storage-mongodb`, `@qordia/storage-s3` (any S3-compatible store) and `@qordia/storage-azure-blob`. Each one creates its own table or collection on first run and uses the database's native compare-and-swap. A company with another database writes its own provider in about 50 to 100 lines of TypeScript, using `@qordia/storage-provider-kit`.
6. **Option B: bring your own API.** A company that already has a service (Java, .NET, Python, anything) implements the Qordia Storage Protocol directly. `npx @qordia/storage-conformance --url <url> --token <test token>` runs the protocol test suite against it, including conflicts, isolation and limits, so they know it works before any desktop points at it.
7. **Routing by kind.** The manifest `state.remote` section can send each kind to a different service, for example layouts to the company's own API and settings to `@qordia/storage-server`. Policy (E2) can lock these URLs so users cannot redirect their data.
8. **Local storage stays local.** The SQLite store remains the local cache and offline queue. A policy option `state.local.mode` can be `cache` (default), `memory` (nothing written to disk, for locked-down machines) or `off`.
9. **Moving data.** `qordia storage export` and `qordia storage import` move documents between services as JSON lines, so a company can start on the reference server and move to its own database later.
10. **The reference Rust server stays** as one more implementation of the same protocol, and passes the same conformance suite. It is no longer the only way to host storage.

### Tasks
- Freeze `state-api.yaml` as the Qordia Storage Protocol `/v1`, with the capabilities endpoint and the token audience.
- Move all conflict and migration decisions to the client in `qordia-workspace`, so the server needs only compare-and-swap. Update the reference server to match.
- Build `@qordia/storage-server` (Node, framework of choice, generated validators from `schemas/`), the `StorageProvider` interface and `@qordia/storage-provider-kit` (test helpers and a reusable contract test suite for providers).
- Build the providers: Postgres, SQL Server, MongoDB and S3 first; MySQL and Azure Blob next. Each passes the provider contract tests against the real database in Docker.
- Build `@qordia/storage-conformance` for Option B APIs.
- Publish a Docker image and a Helm chart for `@qordia/storage-server`, configured by environment variables (`QORDIA_STORAGE_PROVIDER`, `QORDIA_JWKS_URL`, `QORDIA_AUDIENCE`, plus the provider's own settings).
- CLI: `qordia storage serve --provider <package>` (local dev), `qordia storage test <url>`, `qordia storage export` and `import`.
- Docs: "Store layouts in your own database" (Option A), "Implement the storage protocol" (Option B), and a security page on why the desktop never holds database credentials.

### Acceptance
- [x] With `@qordia/storage-sqlserver` behind `@qordia/storage-server`, a layout saved on machine A restores on machine B for the same user, with no Rust installed anywhere in the setup.
- [x] A scan of the runtime, manifest, webview storage and IPC traffic finds no database connection string or credential (test it).
- [x] A request with another user's token cannot read or overwrite this user's documents, whatever the URL says (conformance test).
- [x] Two writers on the same layout get a `412` for the stale write, and the client resolves it by the existing policy.
- [x] Every first-party provider and the reference Rust server pass the same conformance suite.
- [x] A sample Option B server in another language (for example a 100-line Python or .NET example) passes `@qordia/storage-conformance`.
- [x] With `state.local.mode = memory`, nothing is written to disk on the client. Scope: the desk's own copy of the user's layouts and state. What apps store in their pages stays in WebView2's profile, and the refresh token in the OS keyring (docs/manifest.md).

Left open when E12 was done (5 Dec 2026): the CLI's `storage` commands (M8), publishing the image and chart (M9), building the image from the lockfile (E7), role checks for `team` writes, routing by kind and page storage in memory mode (E6), a sync before the desk quits (E9), storage audit events (E4), policy for `state.local.mode`, with `off`, and the remote URLs (E2), and the MySQL and Azure Blob providers (after the pilot), each tracked there.

### Prompt
```
Do enterprise milestone E12 (pluggable storage). The desktop must never hold database credentials or connect to a database; it only calls the storage service over HTTPS with the user's token. First show me: the frozen Storage Protocol v1 (state-api.yaml diff), the change that moves conflict and migration logic fully client-side, the StorageProvider TypeScript interface, and the server's auth and isolation design. Wait for my OK. Then build @qordia/storage-server, the provider kit, the Postgres, SQL Server, MongoDB and S3 providers, and the conformance suite. Reuse the generated schemas and limits; do not hand-copy them into TypeScript.
```

## M6: Module system and first-party modules (about 3 weeks)

**Goal:** a VS Code-style module system. The dock, notification center, launcher and intent resolver are rebuilt as replaceable modules.

Tasks:
- Write `schemas/module-manifest.v1.json`, with id, version, `engine` semver range, permissions and `contributes`. Contribution kinds are dock items, commands with hotkeys, settings, intents, notification actions and interceptors.
- `qordia-modules` (pure) owns:
  - the module registry and engine-range compatibility
  - contribution resolution (merging, conflicts, ordering)
  - the interceptor chain, with a fixed maximum length and a per-interceptor timeout so a slow module cannot block the bus
- `@qordia/module`: `defineModule({ activate(ctx), deactivate() })`. `ctx` gives typed access to dock, notifications, windows, events, auth and settings, each limited by the module's permissions via `qordia-permissions`.
- Module host (runtime plus adapter): load web modules at run time from installed npm packages, local paths or URLs listed in `qordia.json` under `modules`. Run each in a webview and hot reload in dev. A module is a module manifest plus a prebuilt JS bundle, so using one never needs a build step.
- Build the first-party modules on public packages only:
  - `intent-resolver`: replaces the M2 built-in resolver
  - `notification-center`: toasts plus a history panel, action buttons that raise intents, and an OS toast fallback
  - `dock`: a top or side bar with pinned apps, running apps and the channel picker
  - `launcher`: a Ctrl+Space command palette that searches apps, workspaces and commands
  - `inspector`: a dev-only view of live windows, channels, contexts, intents and module activity
- Shared UI pieces (list, search box, toast) live once in a `modules/ui-kit` package.
- Replaceability: setting `modules.dock` to another package swaps the dock with no kernel change.

Acceptance:
- [x] The dock, notifications and launcher work as modules. Removing one from the manifest removes it cleanly.
- [x] A sample third-party module (`examples/modules/audit-log`) logs every broadcast through an interceptor.
- [x] Each module that is denied a permission gets a clear error.
- [x] No first-party module imports anything that is not public, and jscpd finds no duplication across modules.

Prompt:
```
Do milestone M6. Start with the module manifest schema, the qordia-modules API and the ModuleContext .d.ts, and get my OK. Then build the module host, then each first-party module in this order: intent-resolver, notification-center, dock, launcher, inspector. Use the same public API a third party would.
```

## E5: Theming and customisation (needs M3; module parts need M6; about 2 to 3 weeks)

**Goal:** one theme drives the runtime's own windows, every first-party module and, by choice, every app. Customers brand and customise Qordia with config and npm packages only, with no compile and no forked modules.

### Design

**Theme format**
- Themes use the W3C Design Tokens Community Group format, whose first stable version (2025.10) was published on 28 Oct 2025. Tokens live in `*.tokens.json`. Light, dark and high-contrast are modes, resolved with the DTCG Resolver Module. Using the standard means designers can export tokens from DTCG-compatible tools, and Style Dictionary can build them.
- `schemas/theme.v1.json` wraps the tokens with assets and options: product name, logos, app and tray icons, splash screen, fonts, window chrome style, and sounds for notifications.
- Qordia defines one **token contract**: a fixed, documented set of semantic tokens (for example `color.surface`, `color.text`, `color.accent`, `color.danger`, `space.*`, `radius.*`, `font.*`, `elevation.*`, `motion.*`, `chrome.titleBar.*`). First-party modules use only these. A theme must fill every contract token, and may add its own.

**Ownership**
- New domain crate `qordia-theme` (pure) owns theme resolution: merge order, mode selection, token reference resolution, and validation (missing contract tokens, cycles, WCAG 2.2 AA contrast for text pairs). The runtime needs the theme in Rust at start-up for native chrome, splash and tray before any webview opens, so Rust is the single owner. TypeScript only consumes the resolved theme.
- `ThemeSource` port with adapters for a local path, an installed npm package and a URL (with the E2 integrity rules).

**Precedence** (lowest to highest): built-in default theme, then the theme package named in the manifest, then manifest `theme.overrides`, then user preferences if allowed. Machine policy can lock any of it (`LockedSettings`, E2), for example to force the corporate brand but allow dark mode.

**Following the OS**
- Light and dark, high contrast (`forced-colors`), accent colour and reduced motion follow the OS by default, and change live without reloading apps.

**Delivery to apps**
- The preload injects the resolved tokens as CSS custom properties (`--q-color-surface`, …) on every app webview, and updates them live. It adds no style resets, so apps that ignore the theme look exactly as before. Per app, `theme.inject` can be `vars` (default) or `off`.
- `@qordia/platform`: `theme.get()`, `theme.onChange()`, `theme.setMode()` (if policy allows). `@qordia/react`: `useTheme()`.
- `@qordia/theme` (generated at build, not hand-written): a CSS file of the variables, a Tailwind preset and TS types for the token contract, so apps can use the same tokens with any framework.

**Native window chrome**
- Two chrome styles from the theme: `native` (OS title bar, coloured where the OS allows) or `custom` (frameless window with a themed title bar from `modules/ui-kit`, with the channel colour, title and window buttons). Windows 11 backdrop effects (Mica or Acrylic) through Tauri's window effects where supported, falling back to a solid colour.
- Tray icon, splash screen, about box and OS notification icons come from the theme's assets.

**Themes as packages**
- A theme is an npm package with a `qordia-theme.json` and assets, and **no JavaScript**, so it cannot run code. Example: `@acme/qordia-theme`.
- CLI: `qordia add theme <package>`, `qordia theme new` (starter from the default theme), `qordia theme validate` (schema, contract coverage, contrast) and `qordia theme preview` (opens a gallery of every first-party module and window state in each mode).
- The branded installer from M8 takes its name, icons and splash from the theme package, so branding is set once.

### Customisation (beyond the look)

- **Settings framework.** Every module already declares `contributes.settings` (M6). A new first-party `modules/settings` module renders a settings UI from those schemas: one generic form, no per-module UI code. Settings have scopes (`user`, `team`, `machine`), user settings roam through the state service `user` scope (M5), and policy can lock any setting.
- **First-party module options** (all as settings, no code): dock position (top, left, right, floating), size, auto-hide and which items show; launcher hotkey and search sources; notification position, duration and sound; resolver layout.
- **Keyboard shortcuts.** One shortcut registry with user overrides and conflict detection, shown in the settings UI.
- **Replaceable surfaces.** Beyond the M6 rule that any first-party module can be swapped, add named slots for a custom title bar, sign-in screen, splash and empty-workspace screen. A slot is filled by a web module and falls back to the default.
- **Localisation.** All first-party strings go through one i18n package with locale fallback and right-to-left support. A theme package or a separate locale package can add or override strings.
- **Per-team defaults.** Team-scoped theme, settings and layouts can be published by an admin (uses the admin service from E6 when it exists; until then, a team defaults file referenced from the manifest).
- **From E2 (tracked TODO):** the policy key `LockedSettings` goes in `schemas/policy.v1.json` with what enforces it. Done in E5: it names settings, commands (for their keys) and prefixes such as `qordia.dock.*`; the runtime keeps the desk's or the team's value of a locked one, the settings page shows it locked, and the SDK refuses to change it with `permission_denied`.

### Acceptance
- [x] Switching the theme package in the manifest rebrands the dock, launcher, notifications, resolver, title bars, tray icon and splash, with no rebuild.
- [x] Switching the OS to dark or high contrast updates every first-party module and every app that uses the variables, live, with no reload. Run by hand on Windows 11 (13 Dec 2026), under a desk with a brand theme: with the app mode switched to light and back, and high contrast on and off, every module page, the app's page and its title bar took the new look within 2 s, with no page loaded again, and the app with `inject` `off` got no variable.
- [x] An app with `theme.inject: off` renders exactly as before (screenshot test).
- [x] `qordia theme validate` fails on a missing contract token and on a text pair below WCAG 2.2 AA contrast.
- [x] A theme package that contains a `.js` file is refused.
- [x] A setting locked by machine policy shows as locked in the settings UI and cannot be changed through the SDK.
- [x] The settings UI renders settings for a third-party module with no code in `modules/settings` for it.
- [x] Theme resolution is property-tested (precedence, no cycles, every contract token present after resolution).

Left open when E5 was done (13 Dec 2026): the third check passed only with the desk on `system`, its default, as the desk's webviews shared one profile. Done in E6: each app has a profile, and `pnpm test:theme` compares the page of an app with `inject` `off` pixel for pixel on a desk that shows the other mode too. In the first check, the runtime's tests over a fake host show the tray takes the theme's icon, which a remote session's screen cannot show; `pnpm test:theme` checks the rest on the real runtime. Also left: what E6, E9 and M8 track as "From E5" TODOs. Changed from the tasks: settings have the scopes `user` and `machine`, and the team is a layer of values, from a team file the manifest names, rather than a scope. The `title-bar` slot moved to E9, with custom title bars. A theme's `package.json` may list no dependencies, as a later `npm install` without `--ignore-scripts` would run their scripts. A slot's module opens and closes rather than shows and hides, and one that fails gives way to the runtime's own screen until the next session. The desk's error messages, for developers and the log, stay in English. `qordia theme preview` runs on `@qordia/testing` in the browser, not on the runtime (`docs/theming.md`). `pnpm test:theme` joins the CI steps that run the runtime on Windows, but has not run in CI yet, as CI waits on its runners.

### Prompt
```
Do enterprise milestone E5 (theming and customisation). First show me schemas/theme.v1.json, the token contract, the qordia-theme resolution API and precedence, the ThemeSource port, and the theme and settings .d.ts for @qordia/platform. Wait for my OK. Use the W3C DTCG 2025.10 token format and resolver modules. Generate @qordia/theme outputs from the contract; do not hand-write CSS variables in more than one place. If M6 is not done yet, build only the runtime, SDK and chrome parts, and leave the settings module and slots as a tracked TODO.
```

## E6: Data protection, isolation and RBAC (needs M5, M6 and E2; about 2 weeks)

Tasks:
- **Per-app isolation:** each app gets its own WebView2 user data folder or profile and its own WKWebView data store, unless the manifest groups apps into a shared `session`.
- **Encryption at rest:** the local SQLite store is encrypted with a key held in DPAPI or the Keychain through the `SecretStore` port.
- **Data loss controls:** policy-driven capabilities for screen capture blocking (Windows display affinity, macOS window sharing type), clipboard rules between apps, print and downloads, each as a decision in `qordia-permissions` driven by `qordia-policy`.
- **RBAC:** IdP group claims (E3) map to roles. The app directory, team layouts, modules and team theme are filtered by role on the client and on the state server.
- **Admin service (moved here from Part D):** a small service next to the state server that serves signed manifests, the app directory, team layouts, team settings and theme, and fleet heartbeat data. It reuses `qordia-types`, `qordia-policy` and `qordia-workspace`.
- **State server:** tenant isolation, retention and per-user deletion (GDPR), backups and HA guidance.
- **From E12 (tracked TODO):** with `state.local.mode` `memory`, what pages store stays off the disk too: one InPrivate session shared by every webview of the desk, or a profile removed when it quits, on Windows and macOS.
- **From E12 (tracked TODO):** role checks for writes to `team` scope in `@qordia/storage-server`, the Rust state service and the conformance suite. Until then, team documents are read-only to desks.
- **From E12 (tracked TODO):** routing by kind (E12, design point 7): `state.remote.kinds` sends a kind to another service with its own scopes, such as layouts to the company's own API and state to `@qordia/storage-server`. E2's lock on the `state.remote` URLs covers the URL of each kind too, so that routing cannot redirect a user's data.
- **From E2 (tracked TODO):** `DataProtection.*` policy keys for the capture, clipboard, print and download controls, and `StateLocalMode` `off`, with no local store at all.
- **From E3 (tracked TODO):** roles come from `auth.roles` at sign-in, and a restarted desk takes them from the session in the user's keyring, which any program running as the user can change. So the desk's roles only decide what it shows; role checks on the state server read the verified token, never the desk's word. Work roles out again from the ID token a refresh returns, so a user moved between groups need not sign in again and a restored session's roles are replaced once the provider answers. Decide whether apps see the user's roles.
- **From E2 (tracked TODO):** planted packages. A package is looked for in every `node_modules` folder above a local desk, and one found there wins over the runtime's own copy unless `RequireModuleIntegrity` is set. On a shared computer, another user can plant one in a folder any user may create, such as `C:\ProgramData\node_modules\@qordia\dock`, and every desk below it runs that code. Stop the search at folders the user owns, or let the runtime's own copy of an `@qordia/*` package win.
- **From E5 (tracked TODO):** team defaults by role. Until now a desk's manifest names one team file (`team`) of settings, keys and theme tokens for everyone; the admin service serves them per role and replaces the file.
- **From E5 (tracked TODO):** with a WebView2 profile per app, an app with `theme.inject` `off` keeps the system's `prefers-color-scheme` whatever mode the desk shows. While the desk's webviews share one profile, the last window's theme sets it for every page (ADR 0014).
- **From E4 (tracked TODO):** `workspace.published`, recorded through the `Auditor` when a desk publishes a team layout or workspace. The event is in `schemas/audit-event.v1.json` and `qordia-audit` already. The storage services record the write itself (`storage.written`).

Acceptance:
- [x] Two apps without a shared `session` cannot read each other's cookies or storage (test it).
- [x] The local store file is unreadable without the OS-held key.
- [x] With capture blocking on, a screenshot of a protected window is blank.
- [x] A user without the role does not see a restricted app in the launcher, and the state server refuses its team layout.

Left open when E6 was done (14 Dec 2026): macOS, which M9 tracks. The third check passes on Windows and cannot on macOS, as macOS 15 ignores what a window asks for: such a window opens unprotected there, and the log and the audit file say so. On Windows, what WebView2 draws in windows of its own, such as the list of a `<select>`, is not protected. The checks run on the real runtime with `pnpm test:isolation`, `test:state`, `test:protection` and `test:roles`. With Docker, the storage services and the admin service's fleet pass on their real databases (`pnpm test:storage`, which also runs `prune` and `erase`), and the images of all three services build and answer. Not tried: roles with Entra ID or Okta, as the tests sign in at a provider of their own. Changed from the tasks: the admin service holds no team layouts, settings or theme. The storage services have the layouts already, by role, and the team's settings and theme by role are files the manifest pins (`team.roles`), so a signed desk takes none that is not signed. `StateLocalMode` has no `off`, as `memory` keeps nothing on disk either. Apps are not told the user's roles; their own servers read them from the token. Deleting what users left is two commands of `@qordia/storage-server`, `prune` and `erase`, which work on the Rust service's database too.

Prompt:
```
Do enterprise milestone E6. First show me the isolation design per OS, the data-protection capabilities in qordia-permissions, the role mapping and the admin service API. Wait for my OK.
```

## E9: Resilience, multi-monitor, VDI and accessibility (needs M6, about 2 weeks)

Tasks:
- **Resilience:** runtime watchdog, automatic reload of a crashed webview with a capped retry budget, hung-app detection, and a cached last-known-good signed manifest for offline start.
- **Multi-monitor and DPI:** tests for per-monitor DPI with mixed scaling, monitor hot-plug, sleep and resume.
- **VDI:** test on Citrix and Azure Virtual Desktop with non-persistent profiles and no GPU; document where the WebView2 user data folder should live.
- **Window management spike:** Tauri multi-webview for docking groups and tabs (Part D), since it is still unstable and trading users expect it.
- **Accessibility:** first-party modules meet WCAG 2.2 AA, work with Narrator, NVDA and VoiceOver, and support high contrast (E5 provides the high-contrast theme mode). Add axe checks to CI. Prepare a VPAT.
- **From E12 (tracked TODO):** the desk syncs once, for a few seconds at most, before it quits or signs out. Without it, the changes since the last sync wait for the next start on that computer, and a desk with `state.local.mode` `memory`, or on a non-persistent profile, loses them. Done in E9: it hides its windows and syncs for at most 3 seconds, or 2 when the user logs off from Windows (ADR 0017).
- **From E4 (tracked TODO):** memory and processor time per webview. E4 measures the runtime's processes and WebView2's as two groups, as WebView2 shares its renderer processes between the desk's webviews and does not say which page each one serves. Done in E9: WebView2 tells which processes run each window's frames, and each app's memory and processor time go out as `qordia.app.memory` and `qordia.app.cpu`, on Windows.
- **From E5 (tracked TODO):** custom title bars, with the multi-webview spike: the theme's chrome style `custom`, a frameless app window with a title bar from `@qordia/ui-kit` (the window's channel colour, its title, and its buttons), and the `title-bar` slot a module fills. Both need a second webview in the window (`Window::add_child`), which Tauri 2.13 keeps behind its `unstable` feature, so E5 colours native title bars only (ADR 0014). Moved in E9 to Part D, with docking groups, as Tauri 2.13's multi-webview is not ready (ADR 0018).
- **From E5 (tracked TODO):** on macOS, the system's accent colour, "Increase contrast" and "Reduce motion" for `SystemAppearance`, which E5 reads on Windows only; macOS gets light and dark from Tauri. With "Increase contrast", a theme's own `high-contrast` context applies, as macOS forces no colours on pages. Done in E9: read from AppKit, with "Increase contrast" as `more_contrast`, which keeps the theme's colours and the light or dark the user picks; built and linted for macOS, not run on a Mac.

Acceptance:
- [x] Killing a webview process reloads the app within the retry budget.
- [x] The runtime starts offline from the cached signed manifest.
- [x] axe reports no serious issues in any first-party module.

Left open when E9 was done (15 Dec 2026): what this computer cannot run. Qordia has not run on Citrix or Azure Virtual Desktop; `docs/vdi.md` follows Microsoft's and Citrix's guidance and what the runtime writes on Windows 11. Nobody has listened to the desk with Narrator, NVDA or VoiceOver, so `docs/accessibility-conformance.md` is a draft VPAT. The macOS look is not run on a Mac (M9). No monitor was unplugged and the computer did not really sleep: `pnpm test:resilience` moves a window between two monitors of different scales, and suspends the desk's processes for 75 s instead. Custom title bars, the `title-bar` slot and docking groups moved to Part D (ADR 0018). The first check runs as `tools/resilience/run.mjs` and the second as `tools/resilience/offline.mjs`, both in `pnpm test:resilience`, and the third as `pnpm test:accessibility`; all three run on the real runtime and in CI. Changed from the tasks: the watchdog is a second process of the runtime's own binary, which starts the runtime again after it crashes or its event loop is stuck for a minute, at most three times in ten minutes; a hung app asks the user whether to wait or reload; only signed desks start offline, and `OfflineGraceMinutes` also limits how old the kept manifest may be (ADR 0017). Windows 11 with tao took a pixel or two from a window each time the desk put it on a monitor of another scale, so the desk now sets its size back; a user's own drag still rounds by a pixel or two, without adding up.

## M7: Local bridge and Node.js SDK (about 2 weeks)

**Goal:** backend services, scripts and out-of-process extensions in any language join the desktop bus, with `@qordia/node` as the first-class client. No compiling is needed to use it.

Tasks:
- `qordia-adapter-bridge`: a second `Transport` for the same `qordia-fdc3` agent, over a localhost WebSocket. It speaks FDC3 Desktop Agent Communication Protocol messages defined in `schemas/ipc/`, with no second message format.
- Bridge security: listen on loopback only. Clients authenticate with a one-time token the runtime writes to a user-only file (or passes to processes it launches). Every client gets an app identity from the manifest and the same permission checks as a webview. Connection and message caps come from `limits.rs`.
- `@qordia/node`, built on `@qordia/protocol`:
  - `connect({ appId })` finds the running desk automatically
  - the full FDC3 API (`broadcast`, `addContextListener`, `raiseIntent`, `addIntentListener`, channels)
  - `state` and `auth.getToken(scope)`
  - automatic reconnect with bounded backoff
  - typed errors identical to the browser SDK
- Out-of-process extensions: a manifest entry `extensions[]` with `{ "package": "@acme/excel-bridge" }`. The runtime starts the extension's prebuilt binary (resolved from its npm platform package), supervises it, and restarts it within a capped retry budget.
- Templates for out-of-process extensions in Node (no compile), Rust and .NET. Rust and .NET templates include a CI workflow that publishes prebuilt binaries as per-platform npm packages, so users of the extension never compile.
- Headless mode: `qordia-runtime --headless --manifest ...` runs the agent and bridge without windows, for CI and backend integration tests.
- **From E2 (tracked TODO):** the policy key `BridgeEnabled`: when 0, the runtime opens no bridge.
- **From E4 (tracked TODO):** the bridge records `bridge.connected` and `bridge.rejected` through the desk's `Auditor`. Both are in `schemas/audit-event.v1.json` and `qordia-audit` already, with the app or extension they name; a rejection gives its `code` and never the token it was offered.

Acceptance:
- [x] A Node script with only `npm i @qordia/node` broadcasts a context that a desktop app receives, and handles an intent raised from a desktop app.
- [x] A client without a valid token, or asking for a permission not in its manifest entry, is rejected with a typed error (test it).
- [x] An extension installed with `npm i` (prebuilt binary, no toolchain) is started, supervised and restarted by the runtime.
- [x] The FDC3 conformance suite passes over the bridge transport as well as over Tauri IPC.

Left open when M7 was done (17 Dec 2026):
- The release workflows of the Rust and .NET templates have not run, as they publish to npm with an `NPM_TOKEN` secret. `pnpm test:extensions` packs their binaries with `qordia extension pack`, as those workflows do, installs them with plain npm and runs them on the desk.
- This computer has the .NET 9 SDK, not 10, so the .NET template ran here built for .NET 9, and the test says so.
- Nothing of M7 has run on macOS (M9).
- The suite's `ChannelChangedEvent` test does not run over the bridge: a user changes an app's channel in the dock, which lists only windows. Since NA2 the dock lists programs too, and the test runs.

How the checks run, all on the real runtime. CI is set to run each of them on its Windows runner, but has not yet run this branch:
- The first two run as `pnpm test:bridge`, with `@qordia/node` installed by plain npm from packed tarballs, and as the Rust tests of `qordia-adapter-bridge` and `qordia-runtime`.
- The third runs as `pnpm test:extensions`, with the Node.js, Rust and .NET templates.
- The fourth runs as `pnpm conformance`: 137 tests pass over Tauri IPC and 136 over the bridge.

Changed from the tasks (ADR 0019):
- Programs prove their app with a secret for each run of the desk, in a file only the user may read, not a one-time token. The runtime gives each extension it starts a secret of its own. The handshake follows the draft of FDC3's WebSocket Connection Protocol.
- An entry of `extensions[]` is `{ "source": "@acme/pricer" }`, with optional `roles`, like an entry of `modules`. An extension is a module whose `qordia-module.json` gives `process`.
- The runtime's binary is `qordia-shell`, so the flag is `qordia-shell --headless`.
- A headless desk does not start if it would wait for a person, or if its modules intercept broadcasts. Its agent starts no app, so `fdc3.open` gives `AppNotFound` and intents go only to the programs that run. An intent with several handlers is cancelled at once, since no resolver window can open.

Prompt:
```
Do milestone M7 (bridge and Node.js SDK). First show me the bridge handshake and token design, the @qordia/node .d.ts, and how extension binaries are resolved from npm platform packages. Wait for my OK. Reuse qordia-fdc3 and @qordia/protocol; do not create a second message format or agent.
```

## M8: Zero-compile CLI and templates (about 2 weeks)

**Goal:** the 5-minute developer experience with Node.js only. No Rust, no C++ build tools and no compile step for app developers.

Tasks:
- `npx create-qordia@latest my-desk` creates a `qordia.json` manifest, 2 linked sample apps (React, Vue, Svelte or vanilla) and a `package.json` with `@qordia/cli` as a dev dependency.
- Runtime acquisition:
  - the CLI depends on `@qordia/runtime-<os>-<arch>` optional packages, so npm installs only the matching signed binary
  - if those are unavailable (for example `--no-optional` or a locked-down registry), fall back to downloading from the release URL or an internal mirror set by `QORDIA_RUNTIME_MIRROR`
  - verify the checksum and signature, and cache per version in the user cache folder
  - honour `runtime.version` from the manifest
- `qordia dev`: start the cached runtime with the manifest, start Vite for local apps and modules with hot reload, and open the inspector. It never invokes cargo.
- `qordia add app <name>` and `qordia add module <name>` (web module), and `qordia add extension <name> --node | --rust | --dotnet` (out-of-process).
- `qordia validate`: manifest and module checks with file, line and fix.
- `qordia package` with two modes, neither of which compiles:
  - **Shared runtime (default):** publish `qordia.json` and the static app bundles to any web server. Users with the Qordia runtime installed open `qordia://launch?manifest=<url>`. The CLI prints the link and a desktop shortcut file.
  - **Branded installer:** copy the prebuilt runtime, apply name and icon (Windows resource editing via a Node library such as rcedit, macOS `Info.plist` and `.icns`), embed `qordia.json` and app bundles as resources, and produce an MSI/NSIS or DMG with downloadable tooling. Re-signing with the customer's certificate is a documented, optional step.
- `qordia doctor`: checks Node, WebView2, the runtime cache, signatures and manifest validity. It never asks for Rust unless the user works on a Rust extension.
- Every error message names the problem, the file and line, and the fix, with a docs link.
- Templates are generated from one source per framework, with no hand-copied variants.
- **From E12 (tracked TODO):** `qordia storage serve --provider <package>` (local dev, over `@qordia/storage-server`), `qordia storage test <url>` (over `@qordia/storage-conformance`), and `qordia storage export` and `import`, which move documents between services as JSON lines.
- **From E3 (tracked TODO):** the CLI's downloads (the runtime packages, the release URL and `QORDIA_RUNTIME_MIRROR`) work behind a proxy that wants a password and inspects TLS. Node.js uses the computer's CAs and the `HTTPS_PROXY` variables only when asked, with `NODE_USE_SYSTEM_CA=1` (from 22.19) and `NODE_USE_ENV_PROXY=1` (from 22.21), and the repo asks only for Node.js 22. So the CLI either needs those versions or handles both itself, and `qordia doctor` says which proxy and CAs it uses.
- **From E2 (tracked TODO):** `qordia validate --policy <file>` checks a policy file against `schemas/policy.v1.json` and says what each setting would refuse. `qordia manifest keygen` and `sign` (E2) move into the command structure.
- **From E5 (tracked TODO):** the branded installer takes its name, icons and splash from the desk's theme package (`productName`, `appIcon`, `splash`), so branding is set once. `qordia add theme` and `qordia theme new`, `validate` and `preview` (E5) move into the command structure, and `qordia theme preview` may then open the cached runtime instead of the browser gallery over `@qordia/testing`. Until then, `@qordia/testing`'s `createDesk` could take a theme, so the gallery's module pages also get the theme's logo, product name and notification sound through `ctx.theme`, as a desk gives them, rather than the test desk's default.
- **From M7 (tracked TODO):** the CLI starts a desk headless (`--headless`), so an app developer's CI needs no path to the runtime's binary.
- **From M7 (tracked TODO):** `qordia add extension` starts from the templates in `templates/extension-node`, `-rust` and `-dotnet`, renamed, and `qordia extension pack` (M7) moves into the command structure.
- **From E4 (tracked TODO):** `qordia diagnostics [--manifest <path or URL>] [<file>]`, which runs the cached runtime with `--diagnostics`, its stderr piped, and prints where the zip is. A release build on Windows is no console program, so without it a script must redirect stderr itself (`docs/telemetry.md`).

Acceptance:
- [x] CI job on clean Windows and macOS runners **with no Rust toolchain on PATH** (assert `cargo` is absent) runs `npx create-qordia`, `qordia dev` (smoke), and both `qordia package` modes successfully.
- [ ] Timed on a clean Windows machine with only Node.js: create to two linked apps running in under 5 minutes.
- [x] A tampered runtime download fails signature verification with a clear error.
- [x] `qordia add extension --node` produces a working extension with no compile step.

Left open when M8 was done (18 Dec 2026):
- The first check passed on both systems in one run on CI's runners, 50293995555 on 71cb6d0, and again in 50307609850 on a9cf62c, the commit pull request #23 merged: the jobs `zero compile (windows-latest)` and `zero compile (macos-latest)`, with `cargo` off the PATH. Before that, every step passed on Windows in run 50271567915, and on macOS in run 50288329328. `pnpm test` passes on Linux too, in WSL.
- In that run on macOS the test never ended, as `qordia run` had ended and left its runtime running, which held what the test read. npx hands the CLI the signal its group had a second time, where `sh` runs no process of its own, as on macOS, and the CLI heard only the first. It now hears both until what it started has stopped, which WSL showed with bash as npm's shell, and the test fails a minute after it ends if a program it started still runs.
- The installer for Windows has run here, made by the NSIS 3.13 the CLI downloads and checks, and on CI's runner, with whichever NSIS the CLI found there first: it installed the desk for the user without a word, the desk opened, and its uninstaller took away what it wrote and left a file of the user's beside it. It was not signed, nor downloaded, so SmartScreen never saw it.
- On macOS M8 has run only on CI's runner: the CLI, and the DMG, from which the test copies the app as a user drags it. It was not signed, nor downloaded, so Gatekeeper never saw it (M9). The installed desk opened nothing while it read the key that a desk of the same id kept when it ran from the runtime's own app, and ran once its id was new: the installer signs the app again, ad hoc, and the keychain lets only the program that kept a key read it without asking the user. The test so installs a desk no earlier step ran, as on a computer that never ran it. Signing for macOS is M9's.
- The second check is timed only here: 14 to 19 s from `npx create-qordia` to two linked apps, with npm's cache and the runtime's empty and `cargo` off the PATH, but from a registry on this computer. A clean computer with the public registry needs the packages published (M9).
- M8 ships no key that signs a release of the runtime, so the CLI trusts none yet. The test builds the CLI with a key made for each run (M9 and E7).

How the checks run, all on the real runtime and with no Rust on the PATH: `pnpm test:create` packs what a release would publish, then `tools/create/run.mjs` installs it from a registry of its own and runs each step, as CI's `zero-compile` job does on Windows and macOS. The third and fourth checks are its steps 7 and 3: the CLI refuses a runtime with a file changed (`qordia-shell.exe is not the file its release signed`) and one with its statement changed (`its signature is not of its statement`), and an extension from `qordia add extension --node` joins the desk.

Run by hand on Windows, and by no tool yet: the CLI's download through the mitmproxy of `pnpm test:network`, which wants a password and inspects TLS, with its CA given in `NODE_EXTRA_CA_CERTS` rather than the computer's store. With the password and the CA it downloads; without either it says why and ends. Also `qordia storage serve --provider memory`, and `qordia storage test` against it, which passes, and fails when given a good token as `--bad-token`.

Changed from the tasks (ADR 0020):
- The installer for Windows is a setup program from NSIS, not an MSI, installed for the user alone, and its program is named and drawn with resedit, which needs no native binary, not rcedit.
- An installed desk lives in the folder `desk` of the runtime's resources, so its modules never count as the runtime's own.
- An installer holds no extensions yet, and a packaged desk names no npm packages, as nothing installs them beside it.
- The installer takes its name and icon from the manifest's `platform`, as the runtime does. A theme's `productName` is what the runtime calls itself, not the desk's name, and the runtime shows the theme's splash from the installed desk. Falling back to the theme's `appIcon` is left to M9.
- `qordia storage export` and `import` are left to M9, as they need a design.
- The CLI runs on Node.js 22.12 and later, and downloads the runtime only on 22.21 or 24.5 and later, which follow the computer's proxy and CAs.

Prompt:
```
Do milestone M8 (zero-compile CLI). Write the CLI in TypeScript (commander or citty) as small command handlers over shared services (runtime resolver, config, process runner, template engine), with no duplicated logic between commands. First show me the runtime resolution and verification design and the two packaging modes, and wait for my OK. Add the no-Rust CI job before implementing features.
```

## M9: Distribution, updates and docs (about 2 to 3 weeks)

**Goal:** signed prebuilt runtimes that a pilot customer can install and update, and docs that only ever ask app developers for Node.js.

Changed by ADR 0021 (approved 18 Dec 2026); the tasks below say where.

Tasks:
- Release pipeline (tag-triggered):
  - build the runtime and launcher for win32-x64, win32-arm64, darwin-universal and linux-x64 (linux-x64 only if it builds, as the runtime and its npm package alone)
  - sign the release statement (ADR 0021); Authenticode on Windows and notarisation on macOS come later
  - publish checksums and an SBOM
  - publish to GitHub Releases and as `@qordia/runtime-*` npm packages with npm provenance
  - CI secrets only; never commit certificates
  - **From E12 (tracked TODO):** push the `@qordia/storage-server` image to a registry and its Helm chart as an OCI artifact, then give the chart's `image.repository` that default
- Shared runtime installer: a per-user and a machine-wide MSI on Windows and a PKG on macOS. It installs the launcher, registers `qordia://`, and supports Fixed Version WebView2 and admin config (registry or config file path) (ADR 0021).
- Side-by-side runtimes: the launcher keeps several runtime versions and starts the one a manifest pins, with a fallback rule and a cleanup policy.
- Updates: the runtime self-updates (stable and beta channels, per-deployment pin, rollback) with our own updater (ADR 0021). Desks update by changing the manifest and app bundles on the server, with no reinstall.
- **From E7:** the policy keys `UpdateMode` (`self`, `managed`, `off`) and `UpdateChannel` (`stable`, `beta`), with machine-wide installs defaulting to `managed`.
- Logging to a rotating file, with a redacted "collect diagnostics" command. Done in E4: the log files, the tray's **Collect diagnostics** and `--diagnostics` (`docs/telemetry.md`).
- **From E4 (tracked TODO):** `update.applied` and `update.rejected`, recorded through the `Auditor` when the runtime updates itself or refuses an update. Both are in `schemas/audit-event.v1.json` and `qordia-audit` already.
- **From E4 (tracked TODO):** macOS, which E4 wrote for but never built or ran: the log, audit and crash folders and `--diagnostics`, run on CI's macOS runner. The rest moves to the macOS parity milestone. WKWebView's crashes are not gathered: WebView2's crash folder is Windows only.
- **From E3 (tracked TODO):** the updater's requests go through `Network`, so updates follow the computer's proxies, `CustomCAs` and client certificates. Our own updater fetches through `Network` (ADR 0021).
- **From E3 and E6:** their macOS runs, which need a Mac by hand, move to the macOS parity milestone.
- **From E6 (tracked TODO):** publish the images of `qordia-admin-server` and `qordia-state-server` (`services/Dockerfile`) beside `@qordia/storage-server`'s.
- **From M8:** `qordia storage export` and `import` move to after the pilot.
- **From M8:** the theme's `appIcon` for the program an installer installs moves to after the pilot.
- A docs site (Docusaurus or VitePress). Made early, as `apps/site` (ADR 0016). Left for M9 is what needs a release: the quick start with Node.js only, docs kept per version, and these pages:
  - quick start (Node.js only)
  - FDC3 recipes
  - the module guide and extension guide
  - the `@qordia/node` guide
  - the auth and state guides
  - a manifest reference
  - deployment (shared runtime vs branded installer)
  - engineering standards and the contributor guide (the only page that mentions Rust setup)

Acceptance:
- [ ] A tagged release publishes signed binaries to GitHub Releases and npm, and `npx create-qordia` picks them up on a clean machine. Signed means the release statement until Authenticode and notarisation come (ADR 0021).
- [x] A silent MSI install works for all users. A runtime update from N to N+1 applies, and rollback works.
- [x] Two desks pinned to different runtime versions run side by side.
- [x] The quick start is tested in CI on runners with no Rust toolchain.

Left open when M9 was done (19 Dec 2026):
- The first check waits for the first tag, `v0.1.0-rc.0`, which needs what only the maintainer can add: the npm organisation `qordia` and its `NPM_TOKEN`, the GitHub environment `release` with a required reviewer and `QORDIA_RELEASE_KEY`, and the public half of that key in `packages/cli/runtime-keys.json`, which holds no key yet, so the signing job refuses to sign a tag. Every step before the tag runs on each pull request: release run 50445151755 on 442d972 built the runtime for win32-x64, win32-arm64, darwin-universal and linux-x64, signed one statement of them with a key made for the run, wrote the four MSIs from it, and ran `publish.mjs --dry-run`, which found every asset and `SHA256SUMS` and had npm check each package, the runtimes first and the CLI and `create-qordia` last. The `quick-start` job, `npx create-qordia` from npm on Windows x64 and Arm and on macOS with Rust uninstalled, and the GHCR job run only after a tag.
- The second and third checks are `pnpm test:launcher --msi` on CI's Windows runner, in run 50445151764 on 442d972, all eight steps. A desk pinned to 0.0.1 opens on it, fetched and verified first; that runtime fetches 0.0.2, which its channel offers, and records `update.applied`; desks pinned to 0.0.1 and 0.0.2 run side by side; and a desk with no pin opens on 0.0.2, then on 0.0.1 after `qordia-launcher --rollback`. Then the machine-wide MSIs of both versions install silently for every user beside one launcher, with `POLICYFILE` written as machine policy; the installed launcher opens a desk on the newer; removing each leaves the other, then nothing; and the per-user MSIs do the same under `HKCU`. The two versions are test builds of one commit, signed with a key made for the run: N to N+1 on shipped binaries is `rc.0` to `rc.1` (ADR 0021). The first four steps pass here too, without `--msi`, which installs only where `CI` is set.
- The fourth check is CI's `zero compile` job on Windows and macOS, in the same run: `tools/create/run.mjs` takes `cargo` off the PATH, fails if it still runs, and runs the commands of `docs/start.md` from a registry of its own, `qordia dev` and `qordia package` for the scripts that call them, all but `npm start`. After a tag, `release.yml`'s `quick-start` job runs it from npm.
- Signed means the release statement only. Windows binaries carry no Authenticode signature and macOS ones are not notarised, so an installer downloaded in a browser warns; SmartScreen and Gatekeeper never saw one. SignPath Foundation signs once a release has users; notarisation waits for an Apple Developer account.
- Never run: the MSIs `release.yml` builds have been installed on no computer, x64 or arm64. The launcher's test builds its own with the same `tools/release/msi.mjs`, from debug builds that trust the run's key. Nor `WEBVIEW2FOLDER` with a Fixed Version WebView2, checked only in the MSI's tables, nor the updater behind a proxy, though it fetches through `Network`.
- From E4, CI's macOS runner now builds the runtime and runs `pnpm test:diagnostics`, which collects its logs, audit files and crash folder (run 50445151764). The rest stays with the macOS parity milestone.

Changed from the tasks (ADR 0021):
- Only the release statement is signed, and updates come from our own updater, not `tauri-plugin-updater`, which installs in place and would need a second key.
- Signing and publishing are two approved jobs, as the MSIs hold the signed statement.
- A machine-wide install defaults to `UpdateMode` `managed` through the launcher, which knows where it is installed, and the MSI writes no such policy: that would make the computer look managed to everything that reads policy, and Group Policy deletes it once IT clears the setting.
- The PKG moves to the macOS parity milestone, which has a Mac; M9 ships the MSIs.
- Docs kept per version move to after the pilot, with the second minor release. The site has one version.
- The theme's `appIcon` for an installer's program, and `qordia storage export` and `import`, move to after the pilot.

Prompt:
```
Do milestone M9. List the secrets and certificates CI needs and where I must add them; never generate or commit real ones. Then build the release pipeline, installers, launcher version selection, updater and docs site.
```

## E7: Updates, supply chain and WebView2 governance (needs M9; CI parts can start now; about 1.5 weeks)

Changed by ADR 0021 (M9): updates do not use `tauri-plugin-updater`, so its task is gone, and M9 does `UpdateMode`, `UpdateChannel` and the stable and beta channels.

Tasks:
- **Signing key:** held in an HSM or cloud KMS, with a rotation and revocation plan; each release ships the next public key.
- **Update rings from policy:** `pilot` and `broad` rings beside stable and beta.
- **Supply chain (can start now):** SLSA build provenance with Sigstore attestations for every binary and npm package, a signed CycloneDX SBOM per artifact, npm trusted publishing instead of tokens, `cargo-vet`, `cargo-audit` and `npm audit` gates, and grouped Dependabot or Renovate updates. `qordia verify <file>` checks signature, provenance and SBOM.
- **WebView2:** default to Evergreen as Microsoft recommends, keep Fixed Version as an option and document that the customer must then patch it. Check a minimum WebView2 version at start-up with a clear error. A weekly CI job runs smoke and conformance tests against WebView2 Beta and Dev. Document the `UpdatesSuppressed` window and the `DowngradeVersion` policy (rolls one program's WebView2 back up to four versions; Microsoft's pages give WebView2 149 or 152 as the first to have it, and none says when it became generally available).
- **Platform matrix:** publish supported Windows and macOS versions and the WebView2 minimum.
- **From E12 (tracked TODO):** build the `@qordia/storage-server` image from `pnpm-lock.yaml`, not from what npm resolves when it is built, and run the conformance suite against the image itself in CI.
- **Group Policy and MDM files:** ship the E2 ADMX/ADML and `.mobileconfig` with the installers, with Intune, SCCM, GPO and Jamf guides.
- **From E2 (tracked TODO):** the policy key `UpdateMirrorUrl`, for an internal mirror.
- **From E4 (tracked TODO):** the heartbeat names the update ring, once `UpdateChannel` exists. It names the runtime's and WebView2's versions and the operating system now.

Acceptance:
- [x] A crafted update manifest pointing at an older signed release is refused.
- [x] With `UpdateMode=managed`, the runtime never contacts the update endpoint.
- [x] Every release artifact has a provenance attestation that `gh attestation verify` accepts.
- [x] A machine below the WebView2 minimum shows the clear error.

The third check passed on GitHub on 21 Dec 2026, when the Release workflow ran by hand on `main` after E7 was merged: `gh attestation verify` and `qordia verify` each accepted the attestations of all 44 files, from GitHub and from the release's `attestations.jsonl`. The first two run as `pnpm test:launcher`: a channel that offers a version below one verified has nothing fetched, a newer version whose folder holds an older signed release is refused and not kept, and with `managed` the mirror is asked for nothing. The fourth runs as `pnpm test:webview2` in CI's Windows job, and weekly on Edge Beta and Dev. Changed from the design: the WebView2 minimum is 120.0.2210.55, from the SDK that brought the newest interfaces the runtime uses, not 121; a `--headless` desk needs no WebView2; a retired key lists the versions it signed (`qordia.signed`) rather than a bound; signing runs in its own environment, `release-signing`; `pnpm audit` covers the whole lockfile, as tsup bundles dev dependencies; and a pre-release goes to npm's `latest` until a package has a stable version.

Prompt:
```
Do enterprise milestone E7. List the keys, secrets and accounts it needs and where I must add them; never generate or commit real ones. Then show me the update modes, the key rotation plan and the CI supply-chain steps, and wait for my OK.
```

## macOS parity (needs M9 and a Mac; about 1 week)

**Goal:** run on a Mac what E3, E4 and E6 wrote for macOS but never ran there.

Tasks:
- **From E3 (tracked TODO):** the proxies in System Settings, `CustomCAs` beside the system's trust, a proxy that wants a password, a registry token kept with `security add-generic-password` (and whether macOS asks the user before the desk reads it), and how WKWebView pages follow proxies and CAs. Signing in to a proxy as the user (Kerberos) and client certificates from the Keychain are Windows only for now.
- **From E4 (tracked TODO):** the Crashpad monitor and its dumps, and `pnpm test:audit`, `test:telemetry` and `test:crashes`. CI's macOS runner runs `test:diagnostics` since M9.
- **From M9 (tracked TODO):** the PKG of ADR 0021, made with `pkgbuild` and `productbuild` in `release.yml`: the launcher as `/Applications/Qordia.app`, which registers `qordia://`, and each version's runtime in `/Library/Application Support/Qordia/runtimes/<version>`, as a package of its own. Install it silently with `installer -pkg`, open two desks pinned to different versions, and remove a version. M9 shipped the MSIs only.
- **From E6 (tracked TODO):** a data store for each app and `session`, private ones with `state.local.mode` `memory`, the encrypted `state.db` with its key in the Keychain, and the controls for printing, downloads and copies (`docs/data-protection.md`), with `pnpm test:isolation`, `test:state`, `test:clipboard` and `test:roles`.

Acceptance:
- [ ] Each test named above passes on a Mac, or what it cannot do there is written in its docs page.

Prompt:
```
Do the macOS parity milestone. List what needs a Mac by hand and what CI's macOS runner can run, then run each.
```

## AI milestones: agents on the desk (added 20 Dec 2026)

Part D planned one line for AI: a built-in MCP server after the pilot. These milestones replace it with a plan for agents. They come from a review on 20 Dec 2026 of the owner's research notes against the standards, the rival products and this code base. Sources are at the end of this file, except the rivals' own pages. The owner approved the plan on 20 Dec 2026, with every recommendation.

### The thesis, checked

The owner's notes say Qordia should be the open, governed place where any agent meets the user's desktop, not another vendor with its own assistant. That direction holds. Three of its claims hold only in part, and two do not hold as worded:

| Claim | Verdict | Evidence (Dec 2026) |
|---|---|---|
| Open and model-agnostic; rivals bundle an assistant | Partly holds | Two rivals bundle an assistant, but both call themselves model-agnostic and let a firm bring its own model or its own AI UI. "Model-agnostic" no longer sets Qordia apart; "open source, no licence key, no assistant required" does. |
| Not finance-only; none of the interop vendors compete there | Does not hold | One rival sells to contact centres, government and healthcare. The claim holds against another, whose markets are all in finance. We found no open, standards-based agent desktop outside finance, and no use of FDC3 there. |
| Agent-ready developer experience | Partly holds | `llms.txt` docs are table stakes; one rival has them. We found no rival whose agents use the same manifest and TypeScript SDK as its apps. |
| Governance included, not upsold | Partly holds | Rivals have approval dialogs. One rival's AI layer needs a licence key. Microsoft sells agent governance separately (Agent 365, USD 15 a user a month). We found no rival that documents a tamper-evident audit log of agent actions, or control of agents through Group Policy and MDM. |
| Two-way MCP; no one else pitches both | Does not hold | One rival ships an MCP server and shows MCP Apps inline or as workspace windows. Another ships an MCP server, and its headless agents with approvals are in preview. |

The positioning these milestones build towards, confirmed by the owner on 20 Dec 2026:
1. **Open, with no licence key.** The MCP server, the agent gateway and the reference copilot are open source and run on the same signed runtime as every desk. No bundled assistant is needed: the copilot is an app that a firm can replace.
2. **Governance that is enforced, not just described.** Machine policy narrows which agents and endpoints a desk may use. The runtime asks the person in a window that no app or module can script, and a check that cannot be made means no. Every agent action, approval and model call goes into the hash-chained audit log, naming the agent and the user it acts for, with the FDC3 3.0 metadata of what it read.
3. **Agents are apps.** They use the same manifest, permissions, roles and TypeScript SDK as apps, with nothing to compile. The docs are written for AI coding tools as well as for people.
4. **Both directions of MCP under one set of rules.** Agents drive the desk through its MCP server, and agents' MCP Apps open as desk windows. Having both is parity with one rival. What is ours is that both pass the same policy, approvals and records, as do calls to outside MCP servers.
5. **Beyond finance, on open standards.** The first proof is a FHIRcast bridge for a clinical desk (AI9).
6. **Later, with the operating system.** Windows' agent registry and Microsoft's agent governance are things to connect to once they are generally available; the desk supplies what they lack, context shared between apps.

### Rules for every AI milestone

AI1 adds these to CLAUDE.md, beside its rules for the enterprise milestones.
- **Agents are apps.** An agent is an app entry of the manifest with an `agent` section. It has an app id, roles, permissions and an audit identity like any app. There is no second identity system.
- **The rules follow the app, not the API.** Whatever path an agent app uses (`window.fdc3`, DACP over the bridge, a platform call or an MCP tool), its grant, approvals and records apply at one point on that app's input path.
- **Standards first.** Use MCP revision 2026-07-28, and still accept the 2025 `initialize` handshake that many clients use. Use MCP Apps (2026-01-26) for agents' views, FDC3 3.0 for what apps share, and each model provider's own API. Qordia adds no agent protocol of its own. A2A, AG-UI and A2UI stay out of the kernel; A2A can become a module later.
- **No model in the kernel.** The runtime never calls a model by itself. It holds credentials, applies rules and keeps records; agents and the copilot call the models.
- **Approvals fail closed.** An approval that times out, a closed approval window, a locked session, a sign-out or a headless desk each mean no. Interceptors fail open (ADR 0009), so approvals are not interceptors.
- **Policy narrows.** Agent settings in machine policy narrow what desks may do, as the other settings do: one that is not set allows what the manifest asks for, so a developer's computer needs no policy.
- **Model keys stay out of pages and programs.** Keys for models and credentials for outside MCP servers are held like refresh tokens. They live in the keyring or are minted by the broker, and the runtime adds them to each request.
- **What the desk gives an agent is labelled.** Every context the desk gives an agent carries its FDC3 3.0 metadata (source app, trace id, signed or not), so the agent can treat that text as data, not as instructions. Replies from models and outside MCP servers pass through unread, so the agent must label those itself.
- **Records, not contents.** Audit records name the agent, the user, the tool, the decision and sizes. They never hold arguments, contexts, prompts or answers. (An approval prompt shows the person a short summary of the arguments; that is not a record.)
- **Few tools, at the level of a task.** The desk offers a short fixed list of tools. Apps add tools only for the intents they mark for agents, each with a short plain-text description; not every intent becomes a tool.
- **Bounded.** Calls a minute, pending approvals, open views, gateway streams and their sizes all have limits in `qordia-core`'s `limits.rs`, each with a boundary test.
- **Zero compile.** Agents run in pages or on Node.js. The MCP server and the copilot are npm packages. No app developer needs Rust.
- **Docs and site last.** Each milestone ends by updating `docs/` and the site's pages (`apps/site`: the sidebar, the home and IT pages, and any page about what it changed).

### Order

The AI milestones are in the table at the top of Part C: AI0 at any time, AI1 to AI6 as rows 17 to 22, and AI7 to AI9 after the pilot. They add up to about 18 to 19 weeks. Decided on 20 Dec 2026: AI0 now, beside E7; AI1 to AI6 (up to the copilot) before the pilot, so the pilot can try agents; AI7 to AI9 after it.

Not planned now, and what would change that:
- **Agents that act with nobody at the desk.** Every approval here needs a person at the desk, so a headless desk refuses anything that would ask. One rival previews unattended agents. Decide after the pilot how a person could approve from elsewhere.
- **Registering the desk's MCP server with Windows' on-device agent registry.** It is still pre-release. It needs MSIX package identity, an `.exe` server and a tool list fixed in the package, and a contained server cannot see the user's windows. Prototype it once it is generally available.
- **A2A.** Build an outbound client module when a customer has remote agents to hand work to.
- **Agents on other computers reaching the desk** (MCP over Streamable HTTP). Only when a customer needs it, then with the broker's tokens and an `Origin` check, never an open port.
- **MCP Sampling, Roots and Logging.** Deprecated in 2026-07-28; not used.
- **Model budgets.** The gateway records each model call's usage. Enforcing a budget would mean parsing every provider's stream and keeping counts across restarts and computers, so it waits for a customer who needs it.
- **Apple's Foundation Models framework.** It is Swift only, so it would be an out-of-process extension.

## AI0: Docs and tools for AI coding tools (needs nothing; about 1 week)

**Goal:** an AI coding tool working on a Qordia desk finds the right docs, rules and commands without being told where they are.

Design (approved 20 Dec 2026, from research on llms.txt 2.1, AGENTS.md, Agent Skills, the MCP TypeScript SDK v2 and the MCP Inspector, read that day):
- **`/llms.txt`** follows llms.txt 2.1: an H1, a one-line summary as a blockquote, `Base URL: https://qordia.app/`, a line saying each link is a page's Markdown (the SDK reference is HTML at `reference/`, the schemas are at `schemas/`), then one H2 for each group of the sidebar (`apps/site/src/nav.ts`), in its order, with a line `- [title](docs/page.md): its first sentence` for each page. The first sentence is that of the paragraph after the page's title, up to its first `. ` or `:`, with links as their text; a page whose title a list follows, as an ADR's does, has none. The SDK reference is listed as `reference/`, with no copy, and a sidebar link into a section of a page is left out, since the page is there. After the sidebar's groups come "Decision records" (every ADR, by its title) and "For IT" (`it.md`, with its `description`). Every page is listed once, so `docs/security/storage.md` joins the sidebar. Version 2.1 has no "Optional" section.
- **A Markdown copy of every page** sits beside its HTML at the page's own path (`/docs/start.md` beside `/docs/start`, `/docs/index.md` for `/docs/`). It is the source file with its relative links made absolute by the site's own `resolveLink` and `https://qordia.app`; front matter, which only `it.md` has, becomes its title and `description`. The home page has none.
- **`/llms-full.txt`**: the copies of the sidebar's pages, in its order, each followed by a `Source:` line with its address. ADRs are not in it.
- Every page's head links its copy (`rel="alternate" type="text/markdown"`) and `/llms.txt` (`rel="describedby"`). The footer links `llms.txt`.
- The site writes all of these itself, from a new `apps/site/src/llms.ts` called by `publish.ts` before it checks the site's links. Not `vitepress-plugin-llms`: it brings 14 dependencies and does not write 2.1's `Base URL`.
- **`qordia create`** writes into each new desk:
  - `AGENTS.md`, the one copy of the instructions (read by Codex, Copilot, Cursor, Gemini CLI and others), with the text below;
  - `CLAUDE.md`, whose only line is `@AGENTS.md`, since Claude Code reads `AGENTS.md` by itself only where there is no `CLAUDE.md`;
  - the skill `qordia-desk`, kept once in `templates/skills/qordia-desk/SKILL.md` and written to both `.agents/skills/qordia-desk/` (Codex, Gemini CLI, Copilot, Cursor) and `.claude/skills/qordia-desk/` (Claude Code), with only the frontmatter fields of the Agent Skills specification;
  - `.mcp.json` (Claude Code, and Copilot in VS Code), `{"mcpServers":{"qordia":{"type":"stdio","command":"node","args":["node_modules/@qordia/cli/dist/cli.js","mcp"]}}}`, and `.cursor/mcp.json`, the same with `${workspaceFolder}/` before the CLI's path and `${workspaceFolder}` after `mcp`, since Cursor may start a server in another folder; `qordia mcp [folder]` serves the desk in the folder it is given. Both tools ask before they run a project's server. Not `npx qordia mcp`: on Windows `npx` is a `.cmd`, which a program cannot start without a shell, and in a desk not yet installed `npx` would look on npm for a package `qordia`, a name nobody holds. `.vscode/mcp.json` is deprecated, so it is not written.
  - The desk's `README.md` names these files.
- **The skill's frontmatter**: `name: qordia-desk`; `description:` in quotes, since its colon would otherwise end it, `"Build, change and check a Qordia desk: its qordia.json manifest, its web apps linked over FDC3 3.0, its modules and extensions. Use in a folder with a qordia.json, or when asked to add an app, link two apps or fix a manifest problem."`; `license: MIT OR Apache-2.0`. Its body has four short recipes: add a part (`add`, then `validate`, then `dev`); link two apps (`broadcast` and `addContextListener` on a user channel; intents declared in `interop.intents.listensFor`, raised with `raiseIntent` and handled with `addIntentListener`); change the manifest (against its schema, the fewest permissions, no secrets); and when stuck (`search_docs`, `qordia doctor`, `--help`). Under 500 lines.
- **`qordia mcp`** is a stdio MCP server on the official MCP SDK v2 (`@modelcontextprotocol/server`, started with `serveStdio` from `@modelcontextprotocol/server/stdio`), which answers both MCP 2026-07-28 and the older `initialize` handshake. The SDK and `zod`, which the CLI's tool schemas use, are dependencies of `@qordia/cli` (about 21 MB), loaded only by `qordia mcp`. It works in the desk's folder, the one it starts in or the one it is given, and refuses a path outside it, also through a link. The docs' pages and the top-level schemas ship in the CLI's package, copied at build as the templates are, so it works offline and matches the CLI's version. Which pages there are, their addresses and their Markdown copies come from the site's code (`@qordia/site`, a development dependency that the CLI's build bundles), so there is one implementation. The site's search index is a VitePress build file, so the CLI builds its own from the copies' sections, with the options and the 8 hits of the site's search, which move to `apps/site/src/sections.ts`. Its tools:

  | Tool | Input | Output | Annotations |
  |---|---|---|---|
  | `validate` | `manifest` (default `qordia.json`) or `policy` | `{ ok, problems, settings }`, the text `qordia validate` prints, from the same function | read-only, idempotent, closed world |
  | `schema` | `name`: one of the top-level schemas, such as `platform-manifest.v1` | the JSON Schema | read-only |
  | `search_docs` | `query` | the 8 sections that fit best, each `{ title, page, url, text }`, searched with the site's search options | read-only |
  | `read_doc` | `url`: a docs address | the page's Markdown copy | read-only |
  | `add` | `kind` (`app`, `module` or `extension`), `name`, `template` | the new folder, and that `npm install` is still to run | not read-only, not destructive, not idempotent, closed world: writes a new folder and adds its entry to `qordia.json`, never over a file; installs nothing; extensions on Node.js only; no themes |

Validated on 20 Dec 2026 by a Fable agent against the code and the sources; the changes from that check, and from reviewing the code, are in the text above: `node` in place of `npx`, Cursor's file naming the desk's folder, the skill's quoted description, `add`'s wording and annotations, `serveStdio`'s module and `zod`, the rules of `llms.txt`, and the search's own index.

`AGENTS.md`, as `templates/desk` writes it:

```markdown
# {{title}}

This folder is a Qordia desk: `qordia.json`, its manifest, and the web apps, modules and
extensions it names. Qordia runs each app in a window of its own and links them over FDC3 3.0.
Nothing here is compiled; Node.js and npm are all it needs.

## Commands
- `npm run dev` opens the desk, each app on a dev server that reloads it.
- `npx qordia validate` checks `qordia.json` and the modules' manifests as the runtime does. Run it
  after every change to a manifest: each problem names its line, its fix and its docs.
- `npx qordia add app <id> --template react|vue|svelte|vanilla`, `add module <name>` and
  `add extension <name> --node` write a new part from Qordia's templates and list it in the
  manifest. Use them rather than writing a part by hand.
- `npm run build` builds every app; `npx qordia --help` lists the other commands.

## Where things are
- `qordia.json`: the manifest. Its schema is the URL in its `$schema`.
- `apps/<id>/`: one web app each, listed in the manifest's `apps`.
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
- The `qordia-desk` skill walks through the common tasks.
```

Tasks:
- The site: `llms.ts` and its tests, the copies, `llms-full.txt`, the head links and the footer link.
- The CLI: the copy at build of the docs' pages and the schemas (beside the templates), `qordia mcp` and its five tools, and what `qordia create` writes.
- `pnpm test:mcp`: the MCP Inspector's command-line mode (version 2.20 or later, which needs Node.js 22.23.4 or later) against `qordia mcp` in a desk with a broken manifest.
- Docs and site pages: a new `docs/ai-coding-tools.md`, "Build with an AI coding tool", in "Start here" after "The qordia CLI"; `qordia mcp` in `docs/cli.md`; what a new desk's files are for in `docs/start.md`. A changeset for `@qordia/cli`.
- Not done: a command that adds these files to a desk made before AI0. The new docs page says how to add them by hand.

Acceptance:
- [x] `llms.txt` lists every page of the docs once, the sidebar's in its order, and each page's Markdown copy is its source file with its links made absolute (a test in `apps/site`).
- [x] A desk from `npx create-qordia` holds `AGENTS.md`, `CLAUDE.md`, the skill in both folders, `.mcp.json` and `.cursor/mcp.json`; `pnpm test:create` checks them, and a test checks the skill's frontmatter against the specification's rules.
- [x] `pnpm test:mcp`: the MCP Inspector, from the command line, in both its `legacy` and `modern` protocol eras and with `--strict`, lists `qordia mcp`'s tools and runs `validate` on a broken manifest, with the same problems as `qordia validate`.

Prompt:
```
Do AI milestone AI0. Its design was approved on 20 Dec 2026 and is written above. Validate it with a Fable agent against the code, tell me any change that comes out of it, then build it on the branch ai0-coding-tools.
```

## AI1: Agents as apps: identity, grant and records (needs M7, E4 and E6; about 3 weeks)

**Goal:** the runtime knows which apps are agents and what each may do, on every path it can call by, and records every action. In this milestone agents may use `read` tools only, so nothing needs a person yet; AI2 adds approvals.

Design (approved 23 Dec 2026, ADR 0023):
- **Manifest.** An app entry, a web app or `type: "other"`, gains `agent: { "tools": [...] }`, and an intent in `interop.intents.listensFor` may carry `agent: { "description", "risk" }`, both required, which makes it a tool. The description is plain text for models, of at most 1,024 characters, with no control or invisible characters. Only apps mark intents, not modules. The endpoints an agent may call wait for AI4.

  ```json
  { "appId": "assistant", "title": "Assistant", "type": "web", "details": { "url": "assistant/index.html" },
    "permissions": ["windows.manage"],
    "interop": {
      "userChannels": { "listensFor": ["fdc3.instrument"] },
      "appChannels": [{ "id": "acme.orders", "listensFor": ["fdc3.order"] }] },
    "agent": { "tools": ["find_apps", "get_context", "list_windows", "prices__GetPrice"] } }
  ```

  What an app declares in `interop` describes it, but for an agent it is also the limit of what it reads. An intent's tool is named `<app key>__<intent>`, of at most 64 letters, digits, `_` and `-`: Anthropic's API and OpenAI's `FunctionDefinition` refuse a dot, and 64 is OpenAI's cap. Problems, each with a fix: a tool the desk does not have; a tool without the permission it needs; a permission no agent may use (`state.shared`, `settings.manage`, `channels.manage`, `workspaces.publish`, `auth.signOut`); a `session` on an agent, as an app that shares it could act for the agent with no record; an intent that an agent would handle; a marked intent whose tool's name is not allowed.
- **Tools.** `read`: `find_apps`, `get_context`, `list_windows` and the intents marked so. `change`: `share_context`, `raise_intent`, `open_app`, `arrange_windows`, `save_workspace`, `restore_workspace`, `notify` and the intents marked so. `irreversible`: only intents marked so. AI1 runs `read` tools only. The others have a name and a risk, so that a direct call gets the same refusal and record, and `agent.tools()` lists none of them. An intent marked `read` goes only to a running instance of its app: it starts none, and asks nobody to choose.
- **`qordia-agents`** (pure) owns the catalogue of tools, each agent's grant (its manifest section, narrowed to the apps its user's roles give), what each platform command and FDC3 request asks for (the app's own business, a tool, or nothing an agent may do), and the calls a minute. A tool's input is described in JSON Schema: the desk's own from `schemas/`, and an intent's as `{ "context": ... }` from FDC3's context schemas, which are vendored from `@finos/fdc3-context` and made to refer to no other. A tool does not describe its answer yet: AI3 adds that for MCP, the only one that reads it.
- **One set of rules at the two places every request passes.** Platform calls, from pages and from programs on the bridge, are judged in `Runtime::call` before anything else. FDC3 messages are judged in the FDC3 agent, through a port, `Judge`, that `Agent::handle` requires, so no path skips it: requests as they are answered, and a raise once it is known which app would handle it. `agent.call` on an intent raises it through the FDC3 agent, which gives the result back to the runtime. A refused FDC3 request gets `AccessDenied` for channels and `ResolverUnavailable` for the rest, since FDC3 names no error for policy. Nothing is held in AI1, as every decision is made at once.
- **Data boundary.** The FDC3 agent asks the `Judge` before a context goes to anyone. An agent gets the types it declares, on the channels it declares (a type in `userChannels` counts on every user channel), and the results of the intents it raised, always with their FDC3 metadata. It gets nothing from an app whose clipboard setting, with policy, is other than `allow`, nor from an app the desk no longer has. It gets no raised intent, no `open` with a context, no private channel, no channel as a result and no copy kept for the desk, and hears that a context was cleared only where it could read it.
- **Limits.** 60 calls a minute for each agent, refused ones included, and 8 of its intents waiting for a result.
- **Audit.** `agent.connected` and `agent.stopped`: an instance joined or left. `agent.called`: a use of a tool on any path, with its outcome, its duration and its sizes, written as its answer leaves and never collapsed; refusals over the call limit make one counted record a minute. `agent.received`: a context reached the agent by itself, such as a broadcast; it collapses past ten a minute. `agent.rejected`: policy kept an agent off the desk. What no tool covers is `permission.denied`.
- **Policy.** Ordinary narrowing settings, not machine-only: `AgentsEnabled` (0 leaves every agent out, as does a value that cannot be read) and `AllowedAgents` (the app ids that may be agents). An agent that policy refuses is off the desk: it does not become an ordinary app, which could do more. Policy is read at start; AI8 adds the switch while a desk runs.
- **Left for later, and why:** the hash of each tool's description, which nothing uses until a grant is kept (AI2); holding a message for a person (AI2), which cannot reuse `holding.rs`, as that delivers what waits too long, and which needs a longer wait than `window.fdc3`'s 10 seconds; intents raised at an agent ("ask the assistant"), which is a decision of its own.

Validated on 23 Dec 2026 by Fable agents against the MCP, FDC3 and model providers' documents and against the code; what they changed is in the text above.

Tasks:
- Schemas and codegen, the vendored FDC3 context schemas, `qordia-agents` with property tests (a grant never exceeds manifest, role and policy; no path into the FDC3 agent skips the check), the use cases in `qordia-runtime`, the audit events and the policy keys (ADMX, ADML and mobileconfig by codegen).
- `@qordia/platform` and `@qordia/node` gain `agent.tools()` and `agent.call(tool, input)` for agent apps. Refusals use the existing codes in `schemas/error.v1.json` (`permission_denied`, `limit_exceeded`) with a reason in `details`.
- CLAUDE.md gains the rules above and the new crate. Docs: a new `docs/agents.md`, and updates to `docs/policy.md` and `docs/telemetry.md`.

Acceptance:
- [x] An agent app reads a channel's context through `agent.call` and through `window.fdc3`; both give the context with its metadata and an `agent.called` record naming the agent and the user, and `qordia audit verify` passes.
- [x] An agent app that calls `fdc3.broadcast` or `raiseIntent` directly, from a page or over the bridge, is refused, with the same record as through `agent.call` (no `change` tools until AI2).
- [x] A context from a channel the agent does not declare, or from an app whose protection forbids copying out, never reaches the agent (test).
- [x] With `AgentsEnabled` set to 0 by machine policy, no agent joins, and nothing in the manifest turns them back on (property test on precedence).
- [x] An agent over its call limit is refused, and the log holds one collapsed record for the refusals, not one each.

The first, second and fourth run on the real runtime as `pnpm test:agents`, with an agent in a window and one that joins with `@qordia/node`. All five are tests of `qordia-runtime` (`agents.rs`, `agent_tools.rs` and `agent_policy.rs`).

Decided while building it (23 Dec 2026):
- Listening is no use of a tool. An agent that may read a channel may listen on it, with no `agent.called` record and nothing off its call limit, as each context that then reaches it has an `agent.received`. Otherwise a program that joined the desk again after using up its calls would lose its listeners for good.
- An agent hears of other apps' windows only if it may use `list_windows`.
- `get_context` on a declared channel that no app has opened yet answers that there is no context.

Prompt:
```
Do AI milestone AI1. First show me the manifest's agent section and intent marking, the qordia-agents API, the tool catalogue with each tool's risk, where the single check sits on the page and bridge paths, the audit events and the policy keys. Wait for my OK. Nothing in this milestone speaks MCP or asks the person.
```

## AI2: Approvals and interrupt (needs AI1; about 2 weeks)

**Goal:** an agent may change things on the desk, but only after the person agrees, and the person can see and stop what agents do.

Design (approved 23 Dec 2026, ADR 0024):
- **The approval window** is the runtime's own page on the theme scheme, with no script. It is served only to its own window, by the webview's label. Its answers are links under the approval's id that this window's navigation handler alone takes, each once. No command answers an approval.
  - It shows the agent's title and app id, what it wants in the desk's own words, the target, and up to 6 fields of the context, `name` and `id` first, with a count of those left out. What an agent or app wrote is quoted and said to be theirs, cut at 120 characters, with control, bidi and invisible characters replaced.
  - Three answers: Deny (first in the tab order), Allow once, and Allow until sign-out, which is not offered for `irreversible` tools or where policy says no.
  - It opens on top without taking the keyboard, with a system notification beside it. An answer counts only after a second in which nobody clicked in an approval's window and none showed or closed, as they open in the same place.
  - No answer in 60 s, a closed or failed window, a session that locks, expires or ends, an agent that leaves or is stopped, and a headless desk (at once, with no window) all mean no.
- **One approval waits for each agent**, and 8 on the desk. Another call that needs one meanwhile is refused (`approvalPending`); the agent's other calls go on.
- **What was approved is what runs.** The runtime keeps the request and gives it to the same rules again after a yes. The FDC3 agent's `Judge` gains the verdict `Hold`, on which that agent keeps nothing. A raise that would start an app needs approval even if that app marks the intent `read`, and is then a use of `raise_intent`: a new window is a change. A raise that leaves the user a choice asks nothing, unless policy has reads ask, as its answer names the apps: the raise that follows with the chosen app does.
- **Standing grants** belong to the agent, the tool and its target: the app of `open_app`, the intent and app of a raise, the channel of `share_context`, the name of a workspace that it opens or replaces, what `arrange_windows` does. A new workspace is allowed once only. They live in memory until sign-out, until the agent is stopped or until the desk ends, and survive a reconnect. No hash of the tool's description, which cannot change within a run; AI4 adds one for tools from outside.
- **When to ask:** by the tool's risk and policy's minimum. `read` asks only where policy says so.
- **Window mark.** A window an agent opened, moved or sent context to is titled `Chart (changed by Assistant)`, with the theme's `chrome.agent.background` and `chrome.agent.text` on Windows 11, except under high contrast. It goes when the window next gets the keyboard, except in the first 3 s. A window an agent opens does not take the keyboard.
- **Tray.** A submenu, Agents, lists each agent that is connected or was stopped, with its last 3 actions and Stop. Its lines change in place, so an open menu stays, except when an agent joins, leaves, is stopped or does one of its first three things. Stop closes the agent's windows, disconnects its programs, refuses its approval, drops its grants, and keeps it off the desk for the rest of the run, sign-outs included.
- **Audit:** `approval.asked` and `approval.answered` (the agent, user, tool, the approval's id, and how it was answered), `agent.interrupted` (the user stopped it), and the approval's id on the `agent.called` it allowed. None holds the target or what the window showed.
- **Policy:** `AgentApprovals`, the lowest risk that asks (`change`, the default, or `read`), and `AgentStandingGrants` (0 takes Allow until sign-out away). The plan's `irreversible` would have loosened the default, so it is not there.
- **Notifications from agents** have a title and a text only: a button's intent would be raised in the notification center's name.
- **macOS:** the window and the tray come from Tauri, so they are meant to work there too; macOS parity checks them.

A Fable agent checked the design on 23 Dec 2026 against the code, the MCP specification and the browsers' own delays; what it changed is in the text above.

Tasks: the flow in `qordia-runtime`, the seven `change` tools with their input schemas, the window, the window mark and the tray entries in `qordia-adapter-tauri`, the events and keys, and longer waits for agents in `window.fdc3` and `@qordia/node`. `@qordia/testing`'s `createDesk` takes an `approve` function, so approvals run in Vitest on the real runtime in WebAssembly.

Acceptance:
- [x] An agent app calls `open_app` and `share_context`. The approval window shows the summary; Allow opens the app, and Deny returns `permission_denied` with the reason. Both are audit records.
- [x] A timeout, closing the window, locking the session, signing out and a headless desk each refuse a pending call (tests).
- [x] Pressing Enter in another window does not answer the approval (test).
- [x] A module cannot answer an approval (test).
- [x] Stopping an agent from the tray ends its connection and refuses it until the desk restarts, even after a new sign-in.

Prompt:
```
Do AI milestone AI2. First show me the approval window (its text, its answers and how they return without a script), the window mark, the tray entries, the audit events and the policy keys. Wait for my OK.
```

## AI3: The desk as an MCP server (needs AI2; about 1.5 to 2 weeks)

**Goal:** any MCP client on the computer (Claude Desktop, VS Code, Cursor or a company's own agent) drives the desk through AI1's tools, with no new open port.

Design (approved 24 Dec 2026, ADR 0025):
- **`@qordia/mcp-server`** is a stdio MCP server for Node.js on the official MCP TypeScript SDK (v2). It speaks MCP 2026-07-28 and accepts the handshakes of 2025-06-18 and 2025-11-25. It joins the running desk over the bridge as the agent's app, with that app's secret for the run (ADR 0019), and turns MCP's requests into AI1's calls. There is no MCP code in Rust: the runtime keeps the catalogue, the checks, the approvals and the records.
- **Tools** are those the agent may use, by the names and inputs of AI1 and AI2, plus the intents that apps mark. Each says what it answers (`outputSchema`), always an object, as MCP's revisions of 2025 take nothing else: `find_apps` gives `{ apps }`, `list_windows` `{ windows }`, `get_context` and an intent `{ context, metadata }`, `raise_intent` the same or the `apps` to choose from, and `open_app` `{ appIdentifier }`. The annotations `readOnlyHint` and `destructiveHint` follow the risk, but approvals never depend on them. A refusal is an `isError` result with the code and the reason.
- **Resources:** each channel the agent may read, `desk://channels/<id>`, as its latest context with its FDC3 metadata. `get_context`'s own input names those channels, so there is no second list. Reading one is a use of `get_context`. The server listens only on the channels that its client follows.
- **Trace id:** the client's `traceparent`, or one the server makes, is in the MCP result's `_meta` as `app.qordia/traceId`, in the call's audit record, and in the FDC3 metadata of the context that the call sends.
- **Joining asks nothing, and the first use asks the person.** An agent's program waits at the door: it may list its tools, and the first other thing it does has the desk ask whether to let it in, in AI2's window. What it sends meanwhile waits, in order. Clients start their servers as they open, so asking at once would show windows nobody asked for. A no ends the connection, and a program that comes back and does something is asked about again. The tray lists agents at the door too, so the person can stop one.
- **The window names the program**: the one that started the server, as through `npx` the one that connects is always `node.exe`, and the one that connected. `qordia-sys-windows` finds the process behind the connection (`GetExtendedTcpTable`), and its parents follow, past shells and interpreters. "Allow until sign-out" covers the agent and that program. Where nothing but the system or a terminal started it, the window says that it cannot tell, and offers no "until sign-out". So it does on macOS until macOS parity.
- **A headless desk lets agents in without asking,** for tools that read, as nobody is there to ask. It still refuses whatever needs an approval.
- **Policy:** no new key. `AgentStandingGrants` set to 0 covers the door as well.
- **Audit:** `approval.asked`, `approval.answered` and `agent.connected` have the program. `agent.connected` is recorded as the agent is let in.
- **A client that gives up** on a call withdraws its approval, so a late yes does nothing.
- **`qordia add agent <name> --client claude|vscode|cursor|other`** writes the manifest entry and prints the client's MCP settings, with the exact command they run, as MCP's security guidance asks. With `--install` it writes them into the client's settings file after showing them. `qordia remove agent` undoes both. VS Code's settings are the Copilot file, `~/.copilot/mcp-config.json`, as its own format goes in February 2027.
- A call that waits for an approval stays open until the approval ends, with progress for clients that ask for it. No Tasks extension yet.

A Fable agent checked the design on 24 Dec 2026 against the code and the MCP SDK; what it changed is in the text above.

Tasks: the package, `qordia add agent --client` and `qordia remove agent`, `docs/mcp.md`, and a changeset. Tests: on a headless desk for `read` tools and refusals (a headless desk starts no app and asks nobody), on `@qordia/testing` with scripted approvals, and one run on a desk with windows, as `pnpm test:bridge` does.

Acceptance:
- [x] With only `npx`, Claude Desktop (or the MCP Inspector) lists the desk's tools, raises an intent that opens an app after an approval, and reads a channel's context with its metadata.
- [x] A client on the 2025-06-18 handshake works as well as one on 2026-07-28.
- [x] Without the app's secret, or for an app with no `agent` section, the server cannot join: a typed error and a `bridge.rejected` record.
- [x] Each tool call is an `agent.called` record with the trace id that the MCP result carries.
- [x] The desk opens no port beyond the bridge's loopback one (test).

Prompt:
```
Do AI milestone AI3. First show me the tool list with each tool's input and output schema and risk, the resources, how the server finds and joins the desk, how the runtime names the program that connected, and the client settings qordia add agent --client writes. Wait for my OK. Keep MCP out of the Rust crates.
```

## AI4: The agent gateway: models and MCP servers without keys in pages (needs AI1 and E3; about 2 to 2.5 weeks)

**Goal:** agents call models and outside MCP servers with credentials they never see, only where policy allows, with every call recorded. The gateway is custody of credentials, an allowlist and a record: nothing more.

Design (approved 25 Dec 2026, ADR 0026):
- **Endpoints.** The manifest's desk-level `agents.endpoints` names each one, and an agent's section lists those it may use:
  ```jsonc
  "agents": { "endpoints": [
    { "id": "claude", "kind": "model", "url": "https://api.anthropic.com/v1/messages", "auth": { "type": "key" } },
    { "id": "local", "kind": "model", "url": "http://localhost:11434/v1/", "auth": { "type": "none" } },
    { "id": "research", "kind": "mcp", "url": "https://mcp.acme.example/mcp",
      "auth": { "type": "broker", "scopes": ["api://research/use"] },
      "tools": { "search_notes": { "risk": "read" }, "post_note": { "risk": "change" } } }
  ] }
  // in the app's entry
  "agent": { "endpoints": ["claude", "research"], "tools": ["get_context", "research__search_notes"] }
  ```
  A URL is https, or http on loopback. A model's URL that ends in `/` covers what is below it, and any other only itself; either may take a query. An MCP server is one exact URL. No two endpoints overlap, and an id is no app's key.
- **Sign-in there** (`auth.type`): `key`, from the keyring, sent as `Authorization: Bearer` or in the `header` named (`x-api-key`, `api-key` or `x-goog-api-key`); `broker`, a token for `scopes` of the desk's, a resource that no agent may have a scope of; or `none`. A key's entry is of one desk and one origin, not the shared `endpoint:` entry of the audit sinks. `qordia key set <endpoint>` and `qordia key remove <endpoint>` keep it; IT can use `cmdkey`.
- **A desk from the network has no endpoint on this computer.** One on a loopback host is left out, and the question before a desk opens from a link names the hosts its agents reach.
- **The port**, `Outbound` in `qordia-runtime`, sends a request by id and reports back by id, as `IdpClient` does: that it began, what arrived each time the runtime asked for more, and how it ended. `qordia-adapter-http` implements it over `Network`, with no redirects followed. `@qordia/testing` answers requests with a function of the test's.
- **`gateway.fetch`** in `@qordia/platform` and `@qordia/node` is `fetch`, of the provider's own URL. The desk's refusals are responses, 403 or 429, as the SDKs send a rejected `fetch` again. The runtime drops the caller's credentials, cookies, `Origin` and connection headers, and passes an MCP server only the protocol's.
- **Streams** are pulled with three platform commands, the same in a page and over the bridge: `gateway_write` adds a part of a long body, `gateway_send` answers with the status and headers, `gateway_read` with what has arrived. `cancel_tool` gives up on a request as on a call of a tool, since either may wait for the user or at the door. A reply nobody reads is not read from the network.
- **Outside MCP servers.** The runtime reads the request's method, tool name and first arguments, once. It refuses a batch, a compressed body, one over 1 MiB, a key given twice, and `Mcp-Method` or `Mcp-Name` headers that disagree with the body. It lets through `tools/call` for the agent's tools, with AI2's approvals and an `agent.called` record, and what a client needs to connect and to list tools. Resources, prompts and tasks are refused. Replies are not read.
- **Models.** The runtime records `model.called` as the reply ends: endpoint, status, model, duration, and input and output tokens where the reply states them. Calls to models need no approval.
- **Limits:** 32 MiB for a model's request, 64 MiB for a reply, 8 open streams an agent and 32 a desk, 64 MiB of unsent bodies a desk, 10 minutes of silence from the server or unread by the agent, an hour in all, 120 requests a minute an agent.
- **Policy:** `AllowedAgentEndpoints`, the URLs desks may name as endpoints. One outside it is left out, with an `endpoint.rejected` record, and the desk opens.
- An app that brings its own key and calls a model itself is outside the gateway, like any other traffic from a page. The docs say so.

A Fable agent checked the design on 25 Dec 2026 against the code; what it changed is in the text above.

Acceptance:
- [x] A page streams replies from an Anthropic endpoint and from an OpenAI-compatible one (Ollama) through `gateway.fetch`, using each provider's SDK. No key appears in the page, in its storage or in its traffic to the runtime (test). `pnpm test:agents` does so with stand-ins for both, and a page asked Anthropic and Ollama themselves on 25 Dec 2026.
- [x] A URL outside the agent's endpoints, or outside `AllowedAgentEndpoints`, is refused before any network traffic; so is a redirect.
- [x] A `tools/call` to an outside MCP server for a tool the agent may not use is refused, one marked for approval waits for it, and a header that disagrees with the body is refused.
- [x] Gateway calls work behind a proxy that wants a password and inspects TLS (E3's test set-up).

Prompt:
```
Do AI milestone AI4. First show me the endpoint schema, the new port, gateway.fetch's .d.ts, how a stream crosses IPC and the bridge, what the runtime reads from an MCP request, the audit events and the policy key. Wait for my OK. The runtime parses no model reply beyond its usage numbers.
```

## AI5: Agents in TypeScript: SDK, templates and tests (needs AI3 and AI4; about 1.5 weeks)

**Goal:** a web developer has an agent working on their desk within 10 minutes of `qordia add agent`, and tests it without a model.

Design (approved 25 Dec 2026, checked against the code, ADR 0027):
- **`@qordia/agent`:** `deskTools(agent)` and `mcpClient(endpoint, { gateway, state, approve })` both give a `ToolSource`, `{ listTools, callTool }`, the shape of the MCP SDK's client, which takes and gives MCP's `Tool` and `CallToolResult`. `aiTools(...sources)` in `@qordia/agent/ai-sdk` gives them to the AI SDK 7, and runs an agent's uses one after another, as the desk asks about one at a time.
- **Pins:** a hash of each outside tool's name, title, description and schemas, in the agent's state. `listTools` asks `approve(tool)` about a changed one before a model sees its new text; `callTool` lists again and refuses a changed one without asking.
- **`gateway.endpoints()`**, over a new command `list_endpoints`: the id, kind, URL and tools of each endpoint that the agent may reach, so that no agent's code repeats the manifest's URLs.
- **`qordia add agent <name> [--template web|node] [--provider ollama|anthropic|openai]`**, `web` and `ollama` by default, writes `apps/<name>` from `templates/agent-common` and `agent-web` or `agent-node`. `--client` still adds an MCP client instead. `qordia remove agent` takes any agent out of the manifest, and leaves a template's code and endpoint.
- **`@qordia/testing`:** `scriptedModel(turns)`, given to `createDesk` as `endpoints`, and `mcpClientOf(app)` in `@qordia/testing/mcp`, which serves the desk with the real `@qordia/mcp-server`. `desk.connect` also joins an app of `type` `other`, as its program would, so an agent in Node.js is tested too.

Tasks:
- `@qordia/agent`, a small package over `@qordia/platform` and `@qordia/node`:
  - `deskTools()`: the agent's desk tools, in MCP's tool shape, which every agent loop accepts. Each one calls `agent.call`.
  - `mcpClient(endpoint)`: the official MCP client over `gateway.fetch`. As a help to agent authors, it pins each outside tool's description by hash and stops calling a tool whose description changes until the person approves it again. (The runtime does not read replies, so it cannot enforce this itself.)
  - an adapter to the tool format of the Vercel AI SDK (version 7).
  - No agent loop of our own.
- Templates: `templates/agent-node`, an agent program on `@qordia/node` (a `type: "other"` app, which starts itself as ADR 0019 says; its `npm start` runs it beside `qordia dev`), and `templates/agent-web`, an agent page with a chat box. `qordia add agent` writes either, with its manifest entry and endpoints.
- `@qordia/testing`: a scripted model endpoint (it replays canned replies and tool calls) and an in-memory MCP client of the desk's tools.
- An Agent Skill for building agents, in AI0's format.
- `pnpm test:create` makes both agent templates with no Rust on the PATH and runs their tests.

Acceptance:
- [x] After `qordia add agent` and `qordia dev`, the agent answers a question by opening an app and sharing context, with approvals, on a desk with an Ollama endpoint.
- [x] Each template's tests run in Vitest without a model, a network or the runtime.
- [x] With `mcpClient`, a tool whose description an outside MCP server has changed is not called until the person approves it again.

Prompt:
```
Do AI milestone AI5. First show me @qordia/agent's .d.ts, the two templates and the testing additions. Wait for my OK. Do not write an agent loop of our own.
```

## AI6: The reference copilot (needs AI5; about 2 weeks)

**Goal:** a useful assistant that shows the agent desk working, and that a firm can replace with its own.

Design (approved 28 Dec 2026, checked against the code, ADR 0029):
- **`@qordia/copilot`** is an agent app, not a module, so it proves that agents are apps. `qordia add copilot [--provider ollama|anthropic|openai]` installs it from npm and writes its manifest entry, titled "Copilot", and its endpoint. People open it from the launcher and the dock like any app. Nothing in the runtime knows it exists.
- **The model:** an endpoint of kind `model` gains an optional `"model": { "name", "api" }`, with `api` one of `anthropic-messages`, `openai-responses` and `openai-chat-completions`, and `gateway.endpoints()` gives it. The copilot uses the first model endpoint of its entry. `qordia add agent` writes it too, and AI5's templates read the name from there.
- **The loop** is the AI SDK's `ToolLoopAgent` (version 7), on `deskTools()` and `mcpClient()`. `@qordia/agent/ai-sdk` gains `deskFetch`, so that what the desk refuses is not sent again. After 12 steps the copilot stops and says so. Views come in AI7.
- **What it sees:** the desk's apps and the context of the user's channel, as the answers of tools that it uses itself after a question, when they differ from the last ones. The instructions stay the same for a whole chat. "Let it see this" turns the channel's context off: the copilot no longer reads it, and `get_context` answers that its user turned it off. The list of tools stays the same, as Claude refuses its earlier thinking after a change of the tools.
- **Untrusted text:** `labelled(source, from)` in `@qordia/agent` wraps the text of each tool's answer in JSON that says whose it is, and the instructions say that only the user's messages give orders. The page may connect to the desk alone, and draws a model's Markdown with no HTML, images or links to follow.
- **Screens:** start, waiting for an approval, answer with its steps, a refusal, chats, a card for no key and other failures, and a card for a changed outside tool. Strings go through `@qordia/i18n`, colours come from the desk's theme, and accessibility meets E9.
- **Chats** are the app's normal state (M5), so they follow the user's storage rules: at most 20, a key each, without thinking and with long tool answers cut.
- **The example desk** gets the copilot, and its apps declare what they share. "Open a chart" opens a new window even if one is open.

Decided while building it (28 Dec 2026):
- **The desk says more plainly what `open_app` and `raise_intent` do.** Asked for a chart, `qwen3:8b` raised `ViewChart`, which two apps of the example desk handle, and stopped at the list of them: nothing opened in 7 of 7 runs, and most answers said that it had. With the new descriptions a chart showed the instrument in 11 of 11, 6 of them on the real desk. Every agent reads these, not only the copilot.
- **The model may open the chart either way**, by `open_app` or by an intent at the chart. Both are one approval.
- **The price ladder declares no channel context**, as it adds no listener for one. The blotter and the chart do.
- **An interrupted answer keeps what was done.** A step that a stop or a failure cut off stays in the chat with the tools that answered, so the model knows of an app it has opened.
- **MCP servers are asked for their tools one after another**, as an agent has 8 requests under way at most.

Acceptance:
- [x] On the example desk, "open a chart for the instrument in the blotter" opens the chart app with that context, after one approval. `pnpm test:agents` does so with stand-ins for Anthropic and Ollama, and `qwen3:8b` on Ollama did it itself in 6 of 6 runs on 28 Dec 2026.
- [x] It works with an Anthropic endpoint and with Ollama with no code change, only a change of endpoint in the manifest. `node tools/agents/copilot.mjs anthropic` and `… ollama` each open the chart with the real model, `claude-opus-5-6` and `qwen3:8b`, and `pnpm test:agents` does so with stand-ins for both.
- [x] A desk without it still works, and another agent app can take its place. Nothing in the runtime names it. `pnpm test:create` makes desks without it, and one whose agents are from `qordia add agent`.
- [x] Keyboard use and a screen reader pass E9's checks. `pnpm test:accessibility` finds no problem in the copilot's 18 pages, the tests use it by keyboard, and the maintainer went through it with a screen reader on 28 Dec 2026. Nobody has listened to the rest of the desk yet, as E9 says.

Prompt:
```
Do AI milestone AI6. First show me the copilot's screens, how it chooses a model, its prompt and how it marks untrusted text, and the spike's verdict on the AI SDK. Wait for my OK. Use only public packages.
```

## AI7: MCP Apps: agents' views as desk windows (needs AI4 and AI6; about 2 weeks)

**Goal:** an agent's `ui://` views open inside the agent's page or as desk windows. They are sandboxed, and a view's tool calls count as its agent's calls.

Design (a new ADR):
- **The runtime serves views.** A `view` scheme, registered at start like the others, serves each view's HTML from a bounded store in memory, with the view's content security policy as a response header. That policy comes from the resource's declared `connectDomains`, `resourceDomains`, `frameDomains` and `baseUriDomains`, narrowed by `AllowedAgentEndpoints`; anything not declared is denied.
- **Each view runs in an iframe with `sandbox="allow-scripts"` and without `allow-same-origin`,** so each has an origin of its own and no storage shared with other views. (On Windows, Tauri serves scheme `x` as `http://x.localhost`, so the scheme alone would give every view one origin.) A view gets no preload script, no `window.fdc3` and no Tauri capability.
- **The host page** runs the host side of MCP Apps (`@modelcontextprotocol/ext-apps`, its `app-bridge`). For a desk window it is a first-party module, `modules/views`, unless the ADR shows why the runtime must own it. Its calls reach the agent that owns the session through the runtime, under a new caller kind, as sign-in pages have one (`Caller::SignIn`). There, tools without `app` visibility are refused, and AI2's approvals and the records apply.
- **Inline views** sit in the agent's own page, which is their host. Their calls are the agent's calls, so the runtime cannot tell them apart and checks them as the agent's.
- **Protocol, first cut:** initialize; tool input (including partial input), result and cancel; `open-link`, for `https` links only, opened in the system browser after the person confirms; `size-changed`; host context from the desk's theme tokens; and teardown.
- **Display modes.** `inline` in the agent's page; `fullscreen` as a desk window; `pip` as a small window that stays on top.
- Later: `ui/message`, `update-model-context`, and permissions such as writing to the clipboard.
- `@qordia/platform` gains `views.open(resource, session)` for agent apps, and the copilot shows views inline and as windows.
- Policy: `AgentViewsEnabled`.

Acceptance:
- [ ] The views of the example servers in `@modelcontextprotocol/ext-apps` render inline in the copilot and as windows, and their tool calls round-trip.
- [ ] A view that fetches from a domain it did not declare is blocked (test).
- [ ] A view cannot reach `window.fdc3`, Tauri IPC or another view's storage (test).
- [ ] In a desk window, a view's call to a tool that only the model may use is refused, and every call is an `agent.called` record.

Prompt:
```
Do AI milestone AI7. First show me how the view scheme serves HTML from memory, the iframe sandbox, the host page and the messages it relays, whether it is a module, and the CSP rules. Wait for my OK.
```

## AI8: Agent governance for IT (needs AI4; about 2 weeks)

**Goal:** IT can see, limit and prove what agents do across the fleet.

Tasks:
- **Tokens for outside MCP servers without consent screens.** Use MCP's Enterprise-Managed Authorization extension (stable). The broker exchanges the user's ID token for an ID-JAG (RFC 8693 token exchange), then redeems it for an access token bound to each MCP server. The IdP then holds the list of approved servers and can revoke them centrally. This helps firms whose IdP issues ID-JAGs (Okta and Ping among them; the extension's page lists them); on 20 Dec 2026 Entra was not among them. For public clients, use Client ID Metadata Documents (the client's identity is a URL it publishes, instead of registering with each server), never dynamic client registration.
- **Inventory.** The admin service lists the agents, endpoints and MCP servers of each desk by role, beside its app directory. The heartbeat (E4) counts the agents and endpoints in use.
- **Kill switch while the desk runs.** A change to `AgentsEnabled` takes effect without a restart. E2 reads policy at start today, so this needs a re-read on a bounded interval or on the operating system's change notice.
- **SIEM.** The new events in the OTLP, Splunk and syslog sinks (E4), with a field map.
- **Compliance notes** in a new `docs/agents-compliance.md`: which feature supports which obligation. These are EU AI Act Articles 12, 14 and 26 for deployers (logs kept at least six months), the FCA's page on agentic AI, FINRA's test of suspending an agent, the NIST AI RMF, the DORA register of third parties, and HIPAA's audit controls. It states plainly that Qordia supplies tools, not compliance.

Acceptance:
- [ ] With an IdP in Docker that issues ID-JAGs, and Keycloak accepting them (experimental support), a gateway call to an MCP server gets an audience-bound token with no consent screen, and the token never reaches the page.
- [ ] The admin service lists each desk's agents and endpoints by role.
- [ ] Turning `AgentsEnabled` off through policy stops connected agents within the stated time.

Prompt:
```
Do AI milestone AI8. First show me the token exchange in qordia-auth, the admin service's inventory API, how policy is re-read while the desk runs, and the compliance table. Wait for my OK. List any IdP tenant or account I must set up.
```

## AI9: Beyond finance: a clinical desk over FHIRcast (needs AI6; about 1 week)

**Goal:** prove the agent desk outside finance, on an open standard.

Tasks:
- `examples/fhircast-bridge`: an out-of-process extension on Node.js. It subscribes to a FHIRcast 3.0 hub and republishes `Patient-open`, `ImagingStudy-open` and their closes as FDC3 contexts on a channel, and sends the desk's changes back to the hub.
- A sample clinical desk with a worklist, a stand-in image viewer and a report editor. The copilot there may only read and raise one approved intent (draft a report), and the desk shows the audit trail.
- A docs page, "Qordia outside finance", with the FHIRcast-to-FDC3 mapping. It says what the desk is not (a medical device), and that a model provider which sees patient data needs a business associate agreement.

Acceptance:
- [ ] Against a FHIRcast hub in Docker, switching the patient in the hub moves every app of the desk, and switching it in the desk moves the hub.
- [ ] The copilot's draft report goes through one approval and appears in the audit log.

Prompt:
```
Do AI milestone AI9. First show me the FHIRcast-to-FDC3 mapping, the context types and the sample desk. Wait for my OK. Keep the example out of the runtime and its packages.
```

## Window milestones: snapped windows and tabs (added 28 Dec 2026)

Part D had one line for this: snapping, docking groups and tabbed windows, once Tauri has several webviews in a window without `unstable`. A pilot whose people work in tabs and snapped windows all day cannot wait for that. Research and a prototype on 28 Dec 2026 found a way that needs nothing unstable of Tauri, so these run before the pilot. The owner approved this specification on 28 Dec 2026 (ADR 0030). Each milestone still starts with its design step, which checks it against the code as it is by then.

### What people do, and what the desk does for it

This is what people who work on such desks do by hand. It is what the acceptance checks hold the desk to.

| What the user does | What happens | In |
|---|---|---|
| Drags a window near another, or near the edge of the screen's work area | It meets that edge, and lines up with the other's corners | W1 |
| Lets go of it there | The two are a group: dragging either moves both, and they come to the front, minimise and come back together | W1 |
| Drags the edge that two windows of a group share | Both change size, and neither gets smaller than its least | W1 |
| Holds Ctrl as they drag | The window moves alone, meets nothing, and leaves its group | W1 |
| Drops a window on another's title bar, or on its tabs | The two are tabs of one window | W2 |
| Drags a tab along the strip, out of it, or onto another strip | It changes place, becomes a window that goes on with the pointer, or joins the other window | W2 |
| Saves a workspace, quits, or takes the team's workspace | Tabs, their order, the one in front and the groups come back with the rest | W1, W2 |

Not in these milestones:
- **Panes**, which are apps side by side in one window with a splitter between them. Snapped windows cover most of it. The prototype shows two pages in one frame with a splitter that follows the pointer (4 ms a step), so W2 must not rule them out. The pilot does not split windows, so they wait until somebody needs them.
- **Windows of other programs.** Only the desk's app windows snap to each other and share a frame. Modules' windows, such as the dock, and the desk's own pages never do.
- **A tab strip that a module draws**, and title bars of our own (ADR 0018).
- **macOS.** It has window tabs of its own, which Tauri can turn on (`tabbing_identifier`), and nothing like the message that a window gets while it is dragged. A desk there opens a saved layout as separate windows until there is a design for it.

### What the prototype showed

It is a Tauri program of its own, in `prototypes/window-groups` on the maintainer's branch `window-groups-prototype`, which is neither published nor to be merged. It measures itself on Windows 11, WebView2 159, with one screen at 100% and one at 150%. It compared two ways to make tabs, neither of which needs `unstable`:

- **Lent page.** A frame is a window with the system's title bar and a page of ours below it, the strip. Each app keeps its own window, hidden, and the frame borrows its page: `SetParent` on the child window that wry puts each webview in.
- **Windows on top.** Each app's window, with no frame, is kept above the area under the strip.

| Measured, over several runs | Lent page | Windows on top |
|---|---|---|
| Tab switch until the page shows, never blank | 2 to 12 ms, 13 at most | 4 ms, 8 at most |
| Page against its strip while the window moves | never apart | up to 3 px apart, 16 px in a fast drag |
| Page's edge against the window's as it changes size | up to 7 px behind | up to 7 px behind |
| A frame kept out of screenshots keeps its page out | yes | no, each window needs it |
| A page behind another tab | hidden: events arrive in 1 ms as before, timers run once a second | says it is visible, and works at full speed |
| A tab out of its frame and in again, 100 times | page, typed text and timers kept, 13 to 16 ms each | the same, 34 ms each |

**So W2 uses the lent page.** Both ways also passed these: a group of two moves in 3 ms a step and never looks more than 2 px apart; pages have the scale and size of their frame on a screen of another scale and back; maximising and restoring; a layout saved and opened with its tabs, order, front tab and groups. The lent page alone was tried with these: a group keeps its shape, with no gap, on a screen of another scale and back; and UI Automation sees one window with the tabs, their names and the page in front.

With the real pointer, in a run of 20 on 29 Dec 2026, a tab dragged out became a window that went on with the pointer 20 of 20 times, about 65 ms after the press (62 to 74), and was a tab again in all 20 drops on the strip. A press in a lent page gave it the keyboard. In the first run of all, the press did not reach the frame, and we do not know why; it did not happen in the run of 20.

What it did not show, so the milestones must:
- a page with a browser profile of its own, or whose browser process ends or hangs, in a frame;
- a group that minimises or maximises, and a tab that lands under the pointer (the prototype puts it last);
- the keyboard going to and from a lent page in every case: Alt+Tab, a press on the title bar, a dialog that closes;
- a screen reader's own voice, and Remote Desktop;
- Windows' own snapping while ours is on, tried by hand.

### Rules for both

- **One owner.** `qordia-windows` holds the arrangement: which windows are tabs of one frame, in which order, which is in front, and which are snapped together. The adapter reports what the user did and lays out what it is told. Neither the adapter nor a page decides.
- **A window is an app instance, in a tab or not.** Its id, permissions, protection, channel, listeners and saved state stay as they are. No app has to know of tabs.
- **A page is never loaded again** because its window joined, left, moved or changed place.
- **Everything visible has a setting**, under `qordia.desk` like the channel signs, with calm defaults. The desk's own value is in its manifest, in a new `windows` section (`own_desk` in `runtime/settings.rs` reads it), and teams, users and `LockedSettings` in machine policy work as they do for any other.
- **Dragging is never the only way** (WCAG 2.2, 2.5.7). Each thing done by dragging is also in a menu that the keyboard opens.
- **Bounded**: each limit is in `limits.rs` with a boundary test.
- **Zero compile.** Nothing here is work for an app's developer.
- **Our own names and our own design.** Work from this section and from what users see. Do not open, copy or port other vendors' APIs, documentation, packages or sample code.
- **Each ends with** its docs, the site's pages, a changeset, CLAUDE.md's Architecture section and the engineering gates, as every milestone does.

## W1: Snapped windows and groups (needs M5 and E9; about 3 weeks)

**Goal:** windows meet each other's edges as the user drags them, stay together as a group, and come back so.

Design (approved 28 Dec 2026, to check against the code in the design step):

- **The maths is pure, in `qordia-windows`** (`snapping.rs`), on `Area` in physical pixels:
  - `snap(moving, others, work_areas, reach)` gives how far to shift the windows that move, so that the nearest edge within `reach` meets: outer edge to outer edge, and lined up with the other's near corner. The two axes are independent, and a tie goes to the shorter shift.
  - `touch(a, b, least)` says whether two windows share an edge for at least `least` pixels.
  - `move_line(windows, of, side, to, least)` moves a shared edge, and everything that lies on it, as far as each window's least size allows.
  - `at_scale(windows, of, corner, from_dpi, to_dpi)` lays a group out again around the window being dragged. It scales lines, not widths, so windows that touched still do.
- **`Arrangement`**, in the same crate, holds the groups: sets of two or more windows, no window in two of them. W2 adds the tabs to it. `WindowRegistry` owns the only one.
- **What the user sees of a window** is not what the desk knows of it. `WindowState` has the outer corner, with the border that nobody sees, and the size of the content. It gains `seen: Area`, in physical pixels (`DWMWA_EXTENDED_FRAME_BOUNDS`), so that who touches whom is decided in `qordia-windows` and not in the adapter.
- **Ports.** `WindowHost` gains three calls, and `HostEvent` one event. `FakeWindowHost` and the WebAssembly host get them too:

  ```rust
  /// How windows meet each other as the user drags them, or `None` to leave them alone.
  fn snap(&self, how: Option<Snapping>);
  /// Which windows belong together, from now on. The host moves nothing for it.
  fn arrange(&self, arrangement: &Arrangement) -> Result<(), HostError>;
  /// Puts windows where the user is to see them, all at once.
  fn lay_out(&self, windows: &[(InstanceId, Area)]) -> Result<(), HostError>;

  /// The user let go of a window that they dragged, or of its edge. `freed` if they held Ctrl.
  Dragged { instance: InstanceId, freed: bool }
  ```

- **`qordia-sys-windows` gains `drag.rs`**: one subclass for a window, in the manner of `system_menu.rs`, with a safe callback that gets `Began`, `Moving(&mut Area)`, `Sizing(Side, &mut Area)` and `Ended`, for `WM_ENTERSIZEMOVE`, `WM_MOVING`, `WM_SIZING` and `WM_EXITSIZEMOVE`. It always passes the message on, as wry needs `WM_MOVING`.
- **The adapter** (`snapping.rs`) takes one picture of the windows as a drag begins and holds no lock after that. It works out the wish from what the system would do, so a window lets go again as the pointer goes on. It moves the rest of the group in one batch, `DeferWindowPos` (winsafe has it), and does it twice where a monitor changed a window's size. It uses `seen` throughout.
- **Not in `WM_WINDOWPOSCHANGING`**: that also comes for Windows' own snapping, maximising and full screen.
- **What a group does:**
  - Activating one brings the others up behind it. Minimising one minimises all, and restoring one restores all.
  - A window that is maximised leaves the others where they are, and is back among them once restored.
  - A window that a program moves, by `windows.move`, moves alone, unless the call has `group`. It leaves its group if it no longer touches the others, and so does one that a program resizes.
  - After a monitor goes away, a group comes back to the screen as one.
- **Settings:** `qordia.desk.snapWindows` (`true`) and `qordia.desk.snapDistance` (`12`, from 4 to 48 logical pixels).
- **Without the pointer:** each app window's system menu gains **Snap to**, with the other windows by title and the side to go to, and **Leave the group**. The menu has only Channels today, and only where the app shows one: `WindowLook.menu` becomes a list of menus, `system_menu.rs` hears of more than one, and `HostEvent` gains what the user picked.
- **`@qordia/platform`:** `WindowInfo` gains `snapped: string[]`, the other windows of its group, and `WindowEventType` gains `window.arranged`. The calls that snap a window from code came once W1 was done: see "Changed from the design".
- **Saved layouts, `WorkspaceSnapshot` version 2**, in a new file, `schemas/workspace.v2.json`, that has what both milestones need:

  ```jsonc
  {
    "schemaVersion": 2,
    // As today, and "maximised": true for a window that was. Its bounds are then those it goes back to.
    "windows": [ … ],
    // Windows that are snapped together, by their `instanceId`. Of a frame with tabs, the one in front.
    "snapped": [["<instanceId>", "<instanceId>"]],
    // Windows that are tabs of one frame, in order. W1 writes none, and opens these as windows.
    "tabs": [{ "windows": ["<instanceId>", "<instanceId>"], "shown": "<instanceId>" }],
    // As today.
    "channels": [ … ]
  }
  ```

  - `MIGRATIONS` gets its first entry, version 1 to 2, which adds two empty lists.
  - It is the same document for the last session, for a user's workspaces and for a team's. So all three keep tabs and groups, on the computer and through every storage service, with no change to those services.
  - Teams with runtimes of both versions: an older one neither opens a version 2 workspace nor saves over it. It does replace the last session, as ADR 0007 has it, so going back to it loses the tabs and groups of that session. The docs say so.
  - Today a maximised window is saved with its maximised size and comes back at that size, not maximised. The registry now keeps the last place it had before, and `WindowSpec` gains `maximised`.
  - A window that does not come back, as its app is gone or not for the user's role, drops out of its group. A group of one is no group.
  - Bounds are logical, so on a screen of another scale the restored windows of a group can be a pixel apart. The restore puts them on one line again before they show.
- **Limits:** `WindowsPerGroup`, 32.

Tasks, in the order of their commits:
1. `seen` and the place before maximising in `WindowState` and the registry, and layouts version 2 with `maximised`.
2. The maths and `Arrangement`, with their property tests.
3. `drag.rs`, the three calls and `Dragged`, and what a group does.
4. Settings, the system menu, `WindowInfo.snapped` and `window.arranged`.
5. `tools/windows/run.mjs` (`pnpm test:windows`). Nothing in `tools/` moves the pointer or takes pictures of a window as it moves, and `WM_MOVING` cannot be sent from another process, so it needs a helper that uses `SendInput` and reads pixels, as the prototype's `test.rs` does. It refuses to run in a locked or disconnected session, where it would measure nothing.
6. Docs: a new page, `docs/windows.md`, with `platform.md`, `save-state.md`, `manifest.md` and `policy.md`.

Acceptance (`pnpm test:windows` unless it says otherwise; those marked ² need two screens of different scale):
- [x] A window dragged within reach of another meets its edge to the pixel, the two move as one, the shared edge resizes both, neither gets below its least size, and Ctrl takes one out.
- [x] ² A group dragged to a screen of another scale has no gap there, nor once it is back.
- [x] While a group of 8 moves, the desk's own work takes 8 ms a step at most in a release build, and no picture shows two of them more than 2 px apart.
- [x] Minimising, maximising and restoring one window of a group does what the design says.
- [x] Groups and maximised windows come back after a quit, from a user's workspace, and from a team's workspace for another user. A version 1 layout still opens, and a layout with a window whose app is gone opens without it.
- [x] With `snapWindows` off, windows behave as they do now. Machine policy can lock it.
- [x] By keyboard alone, through the system menu, a user snaps two windows and takes them apart.
- [x] Added once W1 was done: an app minimises, maximises and restores windows from its code, and hears of it whoever does it.
- [x] Added with it: an app snaps windows from its code, takes them apart, moves a group, and opens a window in place, snapped to another.
- [x] Property tests: no two moving windows change place against each other; no window ends up in two groups; `snap` never moves a window further than `reach`.
- [x] By hand, the maintainer: Windows' own snapping, snap layouts and Win+arrow keys still work, and snapping feels right.

The maintainer did the last check on Windows 11 on 29 Dec 2026. Left open: Windows 10, on which nobody has run it. `pnpm test:windows` is `tools/windows/run.mjs`, which moves the pointer and so runs on a developer's computer that nobody is using, with `tools/windows/team.mjs`, for a workspace of the team, and `tools/windows/control.mjs`, for what an app does from its code, which CI runs too. The property tests are in `qordia-windows`.

A step of a drag, on an optimised build with its test hooks: the desk's own part, the maths and what it does as each window moves, took 0.2 ms at most, by timers that were in the code for that measurement only. Windows and WebView2 take the rest to move the eight windows: with that, a step took 4 ms at the median, and the longest of about 270 took 6 to 10 ms, by the run. The test times whole steps, and fails at 16.7 ms, a picture at 60 Hz.

Changed from the design:

- An edge that the user drags to resize meets others' edges too, and those of the screen.
- One rule says when a window leaves its group: it no longer touches it, once the user lets go or it has been still for half a second. So `windows.move` needs no rule of its own.
- Windows join only if they are on the same monitor. One that Windows itself has snapped joins none, as it gets its old size back once the user drags it.
- The host reports `DragBegan`, `DragEnded` with how it ended (`DragEnd`), `Minimised`, and `Picked` for the system menu, and of each window whether the system has it aside (`aside`): snapped by the system itself, or on another virtual desktop. `WindowHost::snaps` says whether windows can snap on this system at all, which only Windows can.
- The adapter fills the system menu as it opens, so the runtime does not follow every title. `WindowLook.menu` still has the channels alone.
- A group is put back as one: when a layout opens, and after its monitor went. It gets smaller along its lines if it has to. If one of its windows would get too small, each comes back alone.
- Its last odd pixel is taken out once all its windows are open, not before they show. They open one by one, and hiding the first until the last is there would show the desk later. The lines go where windows start, so a group does not creep from one restart to the next.
- `@qordia/platform` does from code what a user does with a window: `snap`, `unsnap`, `minimize`, `maximize` and `restore`, `snapTo` in `open`, and `group` in `move`. An app has to control each window that it moves, so where only moving another one makes room, there is none. Minimising and restoring take the whole group along, as the title bar's buttons do. Agents get none of it.
- Before a call snaps a window, the runtime has the host report where the windows are at that moment (`WindowHost::report_now`), as reports else come up to a frame later. They come in one order, from one thread. A window with `snapTo` opens where it is to be, by the frame of the window it goes to, and is snapped from there once it is open.

Prompt:
```
Do window milestone W1. Read "Window milestones" in docs/BUILD_PLAN.md and docs/adr/0030-tabs-and-snapped-windows.md first. Check the design against the code as it is now, and show me the ports, the sys crate's API, the snapshot schema version 2 with its migration, and the settings, with what you would change and why. Wait for my OK.
```

## W2: Tabs (needs W1; about 4 weeks)

**Goal:** several apps share one window as tabs, and the user drags them in, along and out without a page noticing.

Design (approved 28 Dec 2026, to check against the code in the design step):

- **A frame** is a window of the runtime's own, which `qordia-adapter-tauri` makes: the system's title bar and, under it, a page of ours, the strip. It has no app instance. It exists only while two or more windows are tabs of it; with one left, that app's window takes its place, at the same corner and size. An app alone in its window has no strip.
- **An app keeps its window**, which is hidden while its page is lent. So its label, IPC, capability, protection, listeners and registry entry stay as they are, and nothing of Tauri's `unstable` is needed.
- **`qordia-sys-windows` gains `lend.rs`** with a safe API: `lend(page, frame)`, `give_back(page)`, `fit(page, area)` and `show(page, bool)`. The prototype found what each has to do:
  - The child window that wry made is the one to move. The controller's `ParentWindow` gives it.
  - wry sizes that child from its own window, which is hidden now, so `fit` sets the child's place and the controller's `Bounds`, and tells the controller that its parent moved. A lent page needs this each time the frame moves, changes size or changes scale.
  - Before a page is lent, its own window gets the frame's place and size, so that it has the scale of that screen.
  - The new page shows before the old one hides, so nothing blank shows between them.
  - A page behind another is told that it is hidden (`IsVisible`), so it saves work as a background tab of a browser does. Events still reach it at once. Timers run once a second.
  - wry goes on laying the lent page out for the window it came from: any `WM_SIZE` there puts it at that window's size again. So the hidden window is sized only when its page is given back, or by `lend.rs`, which puts the page back in its place after.
  - The keyboard goes to the page in front through its controller, on the frame's `WM_SETFOCUS`. The frame's own webview would take it for the strip, so `lend.rs` does not pass that message on.
  - Tauri's focus events keep their label, as they come from the page. A page that moves between windows sends a few in a row, so the adapter reports the last one.
- **One place knows what the user sees.** Much of the adapter takes an app's window for the one on the screen. All of it goes through one function, `seen(instance)`, which gives the frame of a lent page and else the app's own window. This comes first, as a change of its own that changes nothing the desk does. It covers:
  - `host.rs`: move, resize, focus, show and hide, title, look, and `show_apps`, which knows only windows of apps: without it, a frame stays on a locked desk, and unlocking shows the empty window of each lent page.
  - `reports.rs` and `plugin.rs`: the runtime drops the events of a window that is no app's. The adapter reports a frame's place, size and focus for each of its tabs, or saved bounds and `WindowInfo` go stale.
  - `monitors.rs` in the runtime, which brings windows back from a monitor that went: once for a frame, not once for each tab.
  - `edges.rs`, which fits maximised windows beside the dock's edge.
  - `dialogs.rs`, `system_menu.rs`, `channel_icon.rs` and `frame.rs`: a dialog's owner, the menu, the icon, the title bar's colours.
- **What a frame shows** is that of the tab in front: title, channel sign, agent colours, icon. It has one taskbar button and one place in Alt+Tab.
- **Protection:** a frame stays out of screenshots while any of its tabs has to, from before that page is lent until after it is given back. If the system cannot do it, the page is not lent (`protect.rs` fails closed the same way). A frame that waits has none of it left. Everything else that `protection` blocks is in the page and goes with it.
- **Agents:** the sign that an agent has a window shows on its tab too, also behind another.
- **The strip page** is one of the runtime's own pages, in the desk's theme and language, and the first of them that needs a script: About, the splash and the approval window have none, and their policy runs none. So it gets a capability of its own, with only its own calls, which the adapter answers: show, move, take out, close, and what its tabs are. It sees titles, icons and channels, and nothing of the pages.
- **What the strip is to a screen reader:** a `tablist` with one stop for the Tab key. Arrow keys move between tabs, Delete closes one, and Shift+F10 opens a menu with Move to a new window, Move left, Move right, Move to window…, and Close.
- **Keys:** Ctrl+Tab and Ctrl+Shift+Tab go to the next and the previous tab, Ctrl+1 to Ctrl+9 to one by number, and F6 from the page to the strip and back. The SDK's preload script listens for them after the page has, and asks the desk only if the page did not use them (`defaultPrevented`). They do nothing while the keyboard is in a frame of another origin inside the page. No webview tells the desk of keys that a page left, so there is no better way short of taking them from the page.
- **Dragging a tab:**
  1. The strip captures the pointer. Within the strip, the tab changes place.
  2. 24 logical pixels outside it, the runtime takes the tab out: the app's own window shows under the pointer, and Tauri's `start_dragging` hands it to the system's own move, so everything of W1 holds.
  3. Over another strip or title bar, that window is marked as the target. Letting go there makes a tab, at the place under the pointer.
- **`Arrangement` gains the tabs**: for each frame its windows in order and the one in front, two at least, no window in two frames. In a group, a frame counts as one window. `HostEvent` gains `TabAsked` for what the strip asks, and `DragEnd::LetGo` gains `onto`.
- **A frame that waits.** Making a window with a page takes too long under a pointer, so the desk keeps one hidden from the time the desk is idle, while tabs are on. It costs about 20 MB. A frame that is done with becomes the one that waits.
- **When things go wrong:**
  - `remaking.rs` makes an app's window again after a crash or a hang, takes its place from the old one and shows it. For a tab, it makes it hidden (`WindowSpec` says so) and lends the new page at the same place among the tabs.
  - `failures.rs` closes a window of the runtime's own whose page fails, which here would take the tabs with it. For a strip it loads the page again, and the apps' pages stay.
  - Signing out, locking and opening another layout close or hide the frame first, so its last tab does not show as a window for a moment.
  - Closing a frame closes each of its tabs as its own close button would.
- **Settings:** `qordia.desk.tabs` (`true`), `tabIcons` (`true`), `tabCloseButtons` (`true`), `tabChannels` (`true`, the channel's dot on each tab). With `tabs` off, a saved layout opens its tabs as windows.
- **`@qordia/platform`:**

  ```ts
  interface WindowInfo {
    /** The windows that share its frame, in the order of their tabs, itself among them. Empty if it has none. */
    tabs: string[];
    /** Whether it is in front, and not behind another tab or minimised. `state`, which W1 has, says which. */
    shown: boolean;
  }
  /** Opens a window of `appId`, as a tab beside `tabWith` if that is given. */
  open(appId: string, options?: OpenOptions & { tabWith?: string }): Promise<WindowInfo>;
  /** Makes a window a tab of the frame of another, last or at `index`. */
  tab(instanceId: string, onto: string, index?: number): Promise<void>;
  /** Takes a window out of its frame. */
  untab(instanceId: string, position?: Position): Promise<void>;
  ```

  - `open` has `snapTo` since W1. It does not go together with `tabWith`. `snap`, `unsnap`, `minimize`, `maximize` and `restore` on a tab act on its frame.
  - An app does this with its own windows, and with others' if it has `windows.manage`. `focus` shows the tab too. `move` and `resize` on a tab move and resize its frame.
  - Agents get neither call, nor `tabWith`: `qordia-agents` refuses them until a milestone places them. `move_window`, which agents have, refuses a frame that holds a tab the agent may not move.
- **The dock** keeps a button for each app, and its list of windows shows the tab that is picked.
- **Saved layouts:** the desk now writes `tabs` in version 2, and opens them as tabs. Each window's `bounds` stay those of its page at the frame's corner, so it can open as a window by itself, as it does with `tabs` off.
- **Limits:** `TabsPerFrame`, 32.

Tasks, in the order of their commits:
1. Run the prototype again, with `--hands`, on two screens. If a tab does not leave with the pointer 20 of 20 times, settle that first.
2. `seen(instance)`, with nothing changed for the user.
3. `lend.rs`, with a test that fails if wry stops keeping each webview in a child window.
4. The tabs in `Arrangement`, in saved layouts and in `qordia.desk.tabs`.
5. The frame and the strip: `tab`, `untab`, `tabWith`, the menus and the keys. Everything works without dragging now.
6. Lock, sign-out, recovery, protection and dialogs.
7. Dragging a window onto a title bar, and tabs along, out and in.
8. The frame that waits.
9. Docs: `docs/windows.md`, `platform.md`, `save-state.md`, `manifest.md`, `accessibility.md`, `data-protection.md` and the site.

Acceptance (`pnpm test:windows` unless it says otherwise; those marked ² need two screens of different scale):
- [x] With the pointer, a window dropped on a title bar makes tabs, a tab changes place, is dragged out in one gesture, and dropped on another window's strip lands under the pointer, 20 of 20 times.
- [x] Through 100 moves in and out, a page keeps its text, its scroll, an open WebSocket and its FDC3 listeners, and is never loaded again.
- [x] A tab switch shows the page within 50 ms and nothing blank. The same for a tab that was behind for 10 minutes, in a run of its own.
- [x] A broadcast reaches a tab behind another within 20 ms of one in front.
- [x] Two apps with browser profiles of their own share a frame. When the page of one ends or hangs, it comes back as the tab it was, and the other goes on (`pnpm test:crashes`).
- [x] A frame with a protected tab is out of a screenshot whichever tab is in front, and shows again once that tab has left (`pnpm test:protection`).
- [x] A locked desk shows no frame and no tab's empty window, nor does unlocking or signing out.
- [x] Tabs, their order, the one in front and a frame in a group come back after a quit, from a user's workspace and from a team's workspace. With `tabs` off, the same layout opens as windows.
- [x] By keyboard alone, a user makes tabs of two windows, goes between them, changes their order and takes one out. The strip passes the checks of `pnpm test:accessibility`, which has to learn to open one of the runtime's own pages.
- [x] ² On a screen of another scale, a frame's page has the scale and the size of its area, to the pixel.
- [x] A desk that makes no tabs has one more window than before, hidden, and it is made only once the desk's apps have loaded.
- [x] By hand, the maintainer: a screen reader, a Remote Desktop session, and Windows' own snapping of a frame.

Run on 30 Dec 2026 on Windows 11, with screens at 150% and 100%. The maintainer did the last check by hand the same day. Each of the others has a script:

| Script | What it checks |
|---|---|
| `tools/windows/dragging.mjs` | Tabs with the pointer, 20 of 20 times |
| `tools/windows/tabs.mjs` | Tabs from code, by the keyboard alone, on a screen of another scale, and the frame that waits |
| `tools/windows/pages.mjs` | 100 moves, broadcasts and tab switches. `node tools/windows/pages.mjs 10` first leaves a tab behind for 10 minutes |
| `tools/windows/locking.mjs` | Locking, unlocking, signing out and opening a workspace |
| `tools/windows/layouts.mjs`, `team.mjs` | Quits, workspaces, the team's, and `tabs` off |
| `tools/crashes/tabs.mjs` | A page, a strip and the browser process that end or hang |
| `tools/protection/run.mjs`, `tools/accessibility/strip.mjs` | Screenshots, and the strip by axe and the keyboard |

CI runs those that neither move the pointer nor need the keyboard: `team.mjs`, `control.mjs`, `locking.mjs`, `layouts.mjs`, and the protection and accessibility checks. A developer runs the others, `tools/crashes/tabs.mjs` among them. In a debug build, 20 tab switches took 23 to 41 ms at most by the run, from the click to the picture, and those of a tab that was behind for 10 minutes 22 ms. A broadcast reached a tab behind another within 0.5 ms of the one in front.

Changed from the design:

- The desk's keys come from a script of their own, which the runtime puts in every frame of a page of the app's site, not from the SDK's preload script. So Ctrl+Tab also works while the keyboard is in a frame inside the page, of the same site.
- `Lent` gives a page back as it drops. While a page is lent, its own window hears of no new size and nothing shows it, so wry has no occasion to lay the page out again.
- A group knows a frame by one of its windows, `Tabs::known_as`, which stays the same as the user goes between tabs.
- `HostEvent` also has `NotTab`, for a page that cannot be lent, or a frame that cannot stay out of screenshots. Its window stays by itself.
- A drop on a title bar is a way for a drag to end, `DragEnd::Onto { window, index }`, not a part of `LetGo`. The strip says where its tabs are after each change (`lay_strip`), so the desk knows the place under the pointer at once.
- The title bar that a held window would be dropped on has the system's highlight colours, and comes before the held window. One that the held window covered as the drag began is no target until the pointer has left it.
- A page that takes the full screen takes its frame there, and covers the strip.
- The system menu of a window by itself has "Tab with" beside "Snap to", so the keyboard makes tabs.
- `tab` and `untab` are refused while the user has hold of a window, as `unsnap` is. A tab's `size` is that of its page: the strip counts as the frame's.
- The frame that waits is made once two windows of apps are open and their pages have loaded. One that was maximised, minimised or full screen when its tabs went is not kept: another takes its place.
- A new frame shows only once the window of its front tab is open, so no layout opens on an empty one.
- Each strip has tries of its own to load again after it crashes.

Prompt:
```
Do window milestone W2. Read "Window milestones" in docs/BUILD_PLAN.md and docs/adr/0030-tabs-and-snapped-windows.md first, and run the prototype if the branch window-groups-prototype is there. First show me the sys crate's API, `seen(instance)` with each call that goes through it, `Arrangement` with its tabs, the strip's page with its messages, the schema and the .d.ts. Wait for my OK.
```

## W3: Apps that come from another container (needs W2 and a list of what they call; about 1 week)

**Goal:** a team that has its apps in another desktop container moves them, by changing its own code, with a guide that names a Qordia way for each thing the apps do.

Qordia does not imitate another vendor's API: CLAUDE.md rules it out, and it would tie us to names and behaviour that are not ours. Teams call Qordia's own API and `window.fdc3`. One that wants to change many apps at once writes a small adapter in its own repository, over `@qordia/platform`. This takes the place of the shims that E11 and Part D planned.

Start with a list from the team: which calls its apps and its shell make, and what for. Then decide each row that it needs. What we know today, by the job:

| The job | With Qordia today | To decide |
|---|---|---|
| Share context, raise and handle intents | `window.fdc3` (3.0) | An app on FDC3 2.x that uses what 3.0 removed changes those calls, or E10 |
| Pick who handles an intent | The intent resolver module, or one of your own | |
| Open another app | `windows.open`, `fdc3.open` | |
| Open an app at one of its routes | One manifest entry for each route, or a context that says what to show | `route` in `windows.open`, kept to the entry's own origin and saved with the layout |
| Move, size, focus, minimise, maximise, restore and close windows, and snap them together | `windows` | |
| Tabs, groups, layouts | W1, W2 and `workspaces` | |
| Send messages that are not contexts | FDC3 app and private channels, `state.subscribe`, and intents that return a result | |
| Keep an app's state in a layout | `app.onSaveState` | |
| Notifications | `notifications.create` | Changing one, taking it back, and hearing of a press |
| Sign in and get tokens | `auth` | |
| Windows that a page opens itself, for a menu or a report | `window.open` does nothing | Whether an app may open windows of its own origin |
| Downloads | The webview's own list | |
| Keys | A module's commands | Keys for an app |
| Start a program | An extension, which the desk starts | |

Tasks:
- What the list needs of the right column, one design each.
- `docs/moving-to-qordia.md`: the table above, with an example for each row, how to turn a shell's configuration into `qordia.json`, and how to run both desks side by side while moving. It names no vendor and shows no code of one.
- A desk of the examples that has one app on several routes, as tabs.

Design, approved on 30 December 2026, before the team's list came:
- **Routes.** `windows.open(appId, { route })` takes what a link on the app's first page would have, and stays on the scheme, user, host and port of the entry, or on a bundle's one page. The layout keeps it. A window whose app has moved since opens on the first page. Another app's route needs `windows.manage`, and agents open none. A route is not in `workspaces` of the manifest, nor in `WindowInfo`.
- **Titles.** `"window": { "title": "page" }` in an app's entry gives its windows the titles of their pages, at most once a second, cut to 128 characters and without those that nobody sees. A page with no title, or on another origin, leaves the app's. Other apps, agents and approvals know a window by the app's title only.
- **The guide** says "not yet" where there is no way. The list decides whether these are built: changing or removing a notification, `window.open` for the app's own pages and for the user's browser, and asking before a window with unsaved work closes.
- A button of a notification comes back to the window that made it, with `app` and its `instanceId`, so hearing of a press needs nothing new. Keys of one app are its page's own.

The team's list came on 30 December 2026. Of what it has, only hiding a window had no way:
- **Hiding.** `windows.hide` and `windows.show`, over the `show_window` that modules had. A hidden window leaves its group or its frame, its page runs on, and layouts do not keep it. `windows.focus` shows it too. Agents may neither hide a window nor show a hidden one.
- **Finding out which desk it is** is `fdc3.getInfo`, with no call of our own. The guide warns that a check for the old container says no here.
- None of what the guide says "not yet" to is on the list, so none of it is built.

Acceptance:
- [x] Each call on the team's list has a row in the guide, with a Qordia way or a plain "not yet". (`docs/moving-to-qordia.md`.)
- [x] An app with three routes opens as three tabs, and comes back so. (`tools/windows/routes.mjs`, part of `pnpm test:windows`.)

Prompt:
```
Do window milestone W3. I will give you the list of calls the pilot's apps make. First show me each call with its Qordia way or the gap, and a design for each gap worth closing. Wait for my OK. Keep the team's name, code and URLs out of the repository. Do not open another vendor's documentation or packages.
```

## After the pilot

- **From M9 (tracked TODO):** the program an installer installs takes the theme's `appIcon` when the desk has no `platform.icon`, as the runtime's windows do. `qordia-theme` resolves a theme's assets already (`assets.rs`), but `@qordia/theme/engine` does not give them, and a packaged desk's theme is a folder of the desk or a pinned `.tgz`: the engine gives them first, then `packages/cli/src/installer/stage.ts` falls back to them.
- **From M9 (tracked TODO):** docs per version (ADR 0021), with the second minor release: `release.yml` builds the site with the base `/v/<major.minor>/` and attaches it to the release, and `site.yml` puts each minor's newest build under `/v/`, with a version menu.

- **From M8 (tracked TODO):** `qordia storage export` and `import`, which move documents between services as JSON lines, so a pilot can move from one database to another. The protocol lists documents only for their own user, so these need a design first: the provider's own scan (`storage-provider-kit`'s scan helpers) beside the server, or an admin scope on the service. M8 did `storage serve` and `storage test`.
- **From E12 (tracked TODO):** `@qordia/storage-mysql` and `@qordia/storage-azure-blob`, when a customer needs one. Each passes `checkProvider` against the real database in Docker, and the conformance suite behind `@qordia/storage-server`. Until then, a company with either writes its own provider or its own service.

## E11: Coexistence, .NET client and procurement pack (needs E1 and M7; about 2 weeks)

Tasks:
- **Agent Bridging 3.0 (experimental flag):** connect Qordia to the desktop agent of another product, so customers can move one desk at a time.
- **Migration shims** (Part D): W3 has a guide in their place, as Qordia copies no other vendor's API.
- **.NET client** (moved here from Part D), generated from the vendored DACP schemas. Java waits for the FDC3 3.1 Java binding.
- **Procurement pack:** security whitepaper, data-flow diagrams, SIG Lite and CAIQ answers, VPAT (from E9), the support policy (E8) and the pen-test summary. SOC 2 Type II only if Qordia offers a hosted service.
- **Licence:** Apache-2.0 for its patent grant, and DCO sign-off for contributors (if not already decided in M0).

## E10: Optional FDC3 2.x compatibility package (only if a customer needs it; about 1 week)

Run this only if a pilot customer brings FDC3 2.x apps that call functions removed in 3.0 and cannot change them. Otherwise skip it.

Tasks:
- `@qordia/fdc3-compat-2`: an `api/v2.ts` shape over the `core/` that E1 split out. It adds a per-app `fdc3.api` manifest field. It adds back the functions 3.0 removed as thin mappings onto 3.0 calls, and passes 2.x-shaped metadata to old handlers. No second agent and no logic beyond the mapping.
- The SDK picks it per app when the manifest sets `fdc3.api: "2.2"` or the app's AppD `fdc3Version` range excludes 3.0. The compat package is only loaded for those apps.
- Add the FINOS 2.2 conformance runner to CI, run against the facade.

Acceptance:
- [ ] FDC3 2.2 conformance passes against the facade, with no second agent in the dependency tree.
- [ ] Apps without the setting still get the pure 3.0 API.

Prompt:
```
Do enterprise milestone E10 (optional FDC3 2.x compatibility package). First list every function FDC3 3.0 removed and how @qordia/fdc3-compat-2 maps each onto a 3.0 call, and show how the SDK selects it per app. Wait for my OK. Do not change qordia-fdc3 or add a second agent.
```

---

# Part D: Later milestones (phase 2 and 3)

Start these only after a pilot:
- **More language SDKs:** .NET, Python and Java clients for the M7 bridge, generated from the same `schemas/ipc/`.
- **AI:** moved to the AI milestones in Part C (20 Dec 2026). The MCP server among them is a Node.js package on the bridge, not a Rust adapter, and uses the same permission checks.
- **Browser agent:** the same SDK running against an FDC3 2.2 browser-resident agent (evaluate FINOS Sail `@finos/sail-desktop-agent`, or ship `qordia-fdc3` as WASM).
- **Window management:** snapping, groups and tabs moved to the window milestones W1 and W2 in Part C (28 Dec 2026), which do not need Tauri's `unstable`. Left here: apps side by side in one window, and from E9 custom title bars with the `title-bar` slot, once Tauri has several webviews in a window without `unstable` (ADR 0018).
- **Enterprise auth:** Windows integrated auth (Kerberos), client certificates and mTLS, and multiple profiles.
- **Admin:** a remote app directory and config server.
- **Excel:** an Excel adapter.
- **Migration:** W3 has a guide for apps that come from another container. Qordia ships no copy of another vendor's API (CLAUDE.md).
- *Note (3 Dec 2026):* some of these now have E milestones. Kerberos and client certificates are in E3, the remote app directory and config server in E6, the window management spike in E9, and the .NET client and agent bridging in E11.

# Tips for running this with Claude Code

- Keep each session to one milestone. Run `/clear` between milestones; CLAUDE.md, the standards and this plan carry the context.
- Ask for the design (ports, schema, .d.ts or ADR) first, and approve it before any code. This catches most wrong turns cheaply.
- After each milestone, ask: "Run all acceptance checks and `cargo xtask check` for M<n>, report pass or fail with evidence, and update docs/BUILD_PLAN.md checkboxes."
- Use `/code-review` and `/simplify` before merging each milestone branch. `/simplify` is good at spotting duplication and over-abstraction.
- Things Claude Code cannot do for you: signing certificates, Apple and Microsoft accounts, a real identity provider tenant, and testing on physical multi-monitor setups.

---

# Sources for the enterprise milestones

- FDC3 v3.0 release notes: https://github.com/finos/FDC3/releases/tag/v3.0
- FINOS blog, "FDC3 3.0: Secure by Design, Ready for AI, and Easier to Build On" (24 Jun 2026): https://www.finos.org/blog/fdc3-3.0-secure-by-design-ready-for-ai-and-easier-to-build-on
- FDC3 Standard WG meeting, 22 Oct 2026: https://github.com/finos/FDC3/issues/2298
- W3C Design Tokens Community Group, first stable version (28 Oct 2025): https://w3.org/community/design-tokens/2025/10/28/design-tokens-specification-reaches-first-stable-version/
- Design Tokens Format Module 2025.10: https://www.w3.org/community/reports/design-tokens/CG-FINAL-format-20251028/
- Design Tokens Resolver Module 2025.10: https://www.w3.org/community/reports/design-tokens/CG-FINAL-resolver-20251028/
- Tauri security, application lifecycle: https://v2.tauri.app/security/lifecycle/
- CVE-2026-95625 (Tauri updater downgrade): https://www.sentinelone.com/vulnerability-database/cve-2026-95625/
- WebView2 enterprise management: https://learn.microsoft.com/microsoft-edge/webview2/concepts/enterprise
- WebView2 Downgrade Version policy (RM561329): https://mc.merill.net/message/RM561329
- CSA note on EU CRA reporting: https://labs.cloudsecurityalliance.org/research/csa-research-note-eu-cra-reporting-deadline-20260903-csa-sty/

# Sources for the AI milestones

Read on 20 Dec 2026.
- MCP specification 2026-07-28, changelog: https://modelcontextprotocol.io/specification/2026-07-28/changelog
- MCP Streamable HTTP transport: https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http
- MCP authorization: https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization
- MCP security best practices: https://modelcontextprotocol.io/specification/2026-07-28/basic/security_best_practices
- MCP tools: https://modelcontextprotocol.io/specification/2026-07-28/server/tools
- MCP extensions (stages): https://modelcontextprotocol.io/extensions/overview
- MCP Enterprise-Managed Authorization: https://modelcontextprotocol.io/extensions/auth/enterprise-managed-authorization
- MCP Registry (preview): https://modelcontextprotocol.io/registry/about
- MCP Apps specification 2026-01-26: https://github.com/modelcontextprotocol/ext-apps/blob/main/specification/2026-01-26/apps.mdx
- MCP Apps overview and hosts: https://modelcontextprotocol.io/extensions/apps/overview
- MCP TypeScript SDK releases: https://github.com/modelcontextprotocol/typescript-sdk/releases
- FDC3 releases: https://github.com/finos/FDC3/releases
- A2A specification: https://a2a-protocol.org/latest/specification/
- Windows MCP and the on-device agent registry: https://learn.microsoft.com/en-us/windows/ai/mcp/overview
- Windows MCP server identity and containment: https://learn.microsoft.com/en-us/windows/ai/mcp/servers/mcp-windows-identity and https://learn.microsoft.com/en-us/windows/ai/mcp/servers/mcp-containment
- AGENTS.md: https://agents.md/
- Agent Skills specification: https://agentskills.io/specification
- Vercel AI SDK 7: https://vercel.com/blog/ai-sdk-7
- Ollama OpenAI compatibility: https://docs.ollama.com/api/openai-compatibility
- Microsoft Agent 365: https://microsoft.com/en-us/security/blog/2026/05/01/microsoft-agent-365-now-generally-available-expands-capabilities-and-integrations
- GitHub Copilot MCP allowlists: https://blog.github.com/changelog/2026-08-06-mcp-allowlists-in-enterprise-managed-settings/
- OWASP Top 10 for Agentic Applications 2026: https://genai.owasp.org/top-10-for-agentic-applications-2026/
- Spotlighting: https://arxiv.org/abs/2403.14720
- CaMeL: https://arxiv.org/abs/2503.18813
- EU AI Act and its timeline: https://digital-strategy.ec.europa.eu/en/policies/regulatory-framework-ai
- FCA on agentic AI: https://www.fca.org.uk/firms/innovation/ai-approach/agentic-ai
- FHIRcast: https://fhircast.hl7.org/
