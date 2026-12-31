# <picture><source media="(prefers-color-scheme: dark)" srcset="apps/site/public/brand/qordia-wordmark-dark.svg"><img src="apps/site/public/brand/qordia-wordmark-light.svg" alt="Qordia" height="64"></picture>

[![CodeQL](https://github.com/qordia/qordia/actions/workflows/github-code-scanning/codeql/badge.svg?branch=main)](https://github.com/qordia/qordia/actions/workflows/github-code-scanning/codeql)
[![Codecov](https://codecov.io/gh/qordia/qordia/branch/main/graph/badge.svg)](https://codecov.io/gh/qordia/qordia)
[![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/qordia/qordia/badge)](https://scorecard.dev/viewer/?uri=github.com/qordia/qordia)
[![OpenSSF Best Practices](https://www.bestpractices.dev/projects/18924/badge)](https://www.bestpractices.dev/projects/18924)

**[Qordia](https://qordia.app) turns web apps into one desktop.** It is free and open source, for one
developer with a web app or two as much as for a company with hundreds. Each app runs in a native window
of its own, whatever it is built with, and the apps work together: pick a customer in one, and the others
turn to it. It runs on Windows, and [macOS is in beta](docs/platforms.md#macos).

- **Web apps in native windows.** Give Qordia an app's address, and it opens as a window of the desktop.
  The app needs no changes for that, and nobody compiles anything.
- **A desktop app of your own.** One command writes [an installer](docs/cli.md#an-installer) with your
  name and icon on it.
- **Micro-frontends, one platform.** Each team builds, hosts and releases its own app, in any framework.
  One file lists the apps that make up the desk. See
  [micro-frontends on the desktop](docs/micro-frontends.md).
- **Batteries included.** A dock, a launcher, notifications, settings and saved layouts are there from the
  first run, and sign-in and themes when you want them. The desk's own parts are
  [modules, which you can replace](docs/modules.md).
- **An open standard between the apps.** They talk through [FDC3 3.0](docs/fdc3.md), and Qordia passes
  [all 137 tests](docs/conformance.md) of its conformance suite.
- **AI agents that ask first.** An [agent](docs/agents.md) is one more app on the desk. It sees only what
  you allow, and a person approves what it changes. Claude Desktop, VS Code and Cursor can join
  [over MCP](docs/mcp.md).
- **Ready for IT.** [Group Policy and Intune](docs/policy.md) decide what runs, an
  [audit file](docs/telemetry.md) records it, and the data stays on the computer or in
  [your own database](docs/run-a-server.md).

## Try it

With [Node.js](https://nodejs.org) 22.21 or later, or 24.5 or later, and nothing to compile:

```
npx create-qordia my-desk
cd my-desk
npm run dev
```

Two linked apps open. [Build and run a desk](docs/start.md) goes on from there, and
[the docs](https://qordia.app/docs/) have the rest.

Windows that the user drags together [snap and move as one, or become tabs of one
window](docs/windows.md). A desk remembers its windows, and keeps the state of its apps on the computer: [save layouts and
state](docs/save-state.md). To have them follow each user to other computers, and to share layouts
with a team, [run your own server](docs/run-a-server.md): the [storage
server](docs/storage-server.md), with your Postgres, SQL Server, MongoDB or S3. IT can serve signed
desks, and count what runs, with the [admin service](docs/admin-service.md).

> Status: 0.1.0 is the first release, on npm and as [installers for Windows](docs/downloads.md). The
> installers are not signed with Authenticode yet, so Windows warns whoever downloads one. macOS is in
> beta: it builds and passes its tests, but nobody has used a desk there yet.
> [docs/BUILD_PLAN.md](docs/BUILD_PLAN.md) says what is done and what is next.

The rest of this page is for working on Qordia itself, which is Rust, on Tauri 2, and TypeScript.

## Prerequisites

- Node.js 22 and pnpm 11 (`corepack enable` or `npm i -g pnpm`)
- Rust (the pinned version in `rust-toolchain.toml` installs automatically through rustup)
- The [Tauri 2 prerequisites](https://tauri.app/start/prerequisites/) for your OS
- On Windows, [Strawberry Perl](https://strawberryperl.com), which builds the OpenSSL that SQLCipher
  uses. Git Bash finds its own Perl first, which cannot: there, set
  `OPENSSL_SRC_PERL=C:/Strawberry/perl/bin/perl.exe`. The build takes a quarter of an hour, and cargo
  repeats it for each set of packages, so run `node tools/openssl.mjs` once and set the environment it
  prints.
- For the quality gates: `cargo install cargo-deny cargo-machete cargo-vet cargo-llvm-cov`
- For `pnpm build`, which compiles the agent to WebAssembly for `@qordia/testing`:
  `cargo install wasm-pack`

## Commands

| Command | What it does |
|---|---|
| `pnpm i && pnpm build` | Install and build all packages |
| `pnpm dev` | Run the shell |
| `pnpm site` | Build the website into `apps/site/dist` |
| `pnpm conformance` / `pnpm test:sign-in` / `pnpm test:audit` | FDC3 conformance / sign-in / the audit file, in the real runtime (Windows) |
| `cargo xtask check` | Every quality gate (fmt, hygiene, deps, codegen, clippy, machete, deny, vet, audit, jscpd, test with coverage) |
| `cargo xtask check deps clippy` | Only the named gates |
| `cargo xtask codegen` | Regenerate Rust and TypeScript types from `schemas/` |
| `pnpm lint` / `pnpm test` | TypeScript typecheck, eslint, prettier (after `pnpm build`) / Vitest, which first rebuilds the agent for `@qordia/testing` |

## Layout

```
crates/        Rust: core, generated types, domain crates, runtime, adapters, xtask
apps/shell     The Tauri 2 shell (composition root only)
apps/launcher  Opens each desk on the version of the runtime it asks for
apps/site      The website, qordia.app
services/      The reference state server and the admin server
packages/      TypeScript: the SDKs, the CLI, create-qordia and the storage service
templates/     What `qordia create` and `qordia add` write
modules/       First-party web modules (dock, launcher, ...)
schemas/       JSON Schemas: the single source of truth for types
examples/      Sample apps used by tests and templates
docs/          Build plan, engineering standards, ADRs
```

Read [CLAUDE.md](CLAUDE.md), [docs/ENGINEERING_STANDARDS.md](docs/ENGINEERING_STANDARDS.md) and
[docs/adr/0001-architecture.md](docs/adr/0001-architecture.md) before contributing, and
[docs/CONTRIBUTING.md](docs/CONTRIBUTING.md) to find something to work on.

## Licence

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT), at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in
this project by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without
any additional terms or conditions.
