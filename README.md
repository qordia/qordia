# Qordia

An open-source desktop interop platform built on Tauri 2. It runs many web apps in native windows
and shares context and intents between them through FDC3 3.0. The docs start at
[docs/README.md](docs/README.md).

> Status: no release yet, so you build it from source: see [Build and run a desk](docs/start.md).
> [docs/BUILD_PLAN.md](docs/BUILD_PLAN.md) says what is done and what is next.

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
crates/      Rust: core, generated types, domain crates, runtime, adapters, xtask
apps/shell   The Tauri 2 shell (composition root only)
apps/site    The website, qordia.app
services/    The reference state server
packages/    TypeScript: protocol, sdk-fdc3, platform, module, react, testing, cli
modules/     First-party web modules (dock, launcher, ...)
schemas/     JSON Schemas: the single source of truth for types
examples/    Sample apps used by tests and templates
docs/        Build plan, engineering standards, ADRs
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
