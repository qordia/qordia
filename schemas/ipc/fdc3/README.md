# FDC3 3.0 message and context schemas

These files are copied verbatim from the published FINOS packages, version 3.0.1:

- `api/`: from `@finos/fdc3-schema`, `dist/schemas/api/`. The Desktop Agent
  Communication Protocol (DACP) messages, their bases and the shared definitions. Not the
  Web Connection Protocol (`WCP*`) or the `fdc3UserInterface*` messages, which connect a
  browser app to a desktop agent and its iframe UIs, and which Qordia does not use.
- `context/`: from `@finos/fdc3-context`, `dist/schemas/context/`. The messages refer to
  `context.schema.json`, and the generated types treat a context as any JSON value. The context
  types' schemas describe the input of the tools that agents call.

They are © FINOS (the Fintech Open Source Foundation) and licensed under the Apache License,
Version 2.0 (see `LICENSE-APACHE` at the repository root).

Do not edit them. `cargo xtask check codegen` fails when a copy differs from its line in
`SHA256SUMS`, or from the published file, which `pnpm install` puts under
`packages/sdk-fdc3/node_modules/@finos/`. To upgrade, bump every `@finos/*` package together, copy
the new files, run `sha256sum --text api/* context/* > SHA256SUMS` in this folder, then
`cargo xtask codegen`.

`cargo xtask codegen` bundles the messages into one schema (`crates/xtask/src/dacp.rs`) and
generates `qordia_types::fdc3`, and each context type's schema into one that refers to no other
(`crates/xtask/src/dacp/contexts.rs`) in `qordia_types::fdc3_contexts`. TypeScript uses the types `@finos/fdc3-schema` generates from the same
files. See docs/adr/0003-fdc3-agent-and-wire-protocol.md and docs/adr/0006-fdc3-3.md.
