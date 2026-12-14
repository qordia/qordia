# How to contribute

Thank you for looking. Qordia is written in Rust and TypeScript, and is built one milestone at a
time.

## Find something to work on

- [Issues labelled "good first issue"](https://github.com/qordia/qordia/labels/good%20first%20issue)
  are small and explained.
- [The build plan](BUILD_PLAN.md) has every milestone, with what is done and what is left. Notes that
  say "tracked TODO" are work nobody has started.
- macOS is the largest gap. Much of the code is written for it and has never run there.

Say what you plan to do in an issue before you write much of it, so that two people do not do the
same work.

## Set up

Follow [Build and run a desk](start.md). For the checks you also need:

```sh
cargo install cargo-deny cargo-machete cargo-llvm-cov wasm-pack
```

## Before you open a pull request

```sh
cargo xtask check --except miri
pnpm lint
pnpm test
```

The first runs the gates that CI does: formatting, lints, which crate may depend on which, licences,
copied code, tests and coverage. `cargo xtask check deps clippy` runs only the ones you name. Miri,
which looks for undefined behaviour, needs a nightly toolchain and half an hour, so leave it to CI.

- Read [the engineering standards](ENGINEERING_STANDARDS.md). Functions stay under 60 lines, nothing
  recurses, and no code outside tests may panic.
- A change to the crates, or to which depends on which, needs a [decision record](adr/README.md)
  first.
- Types that cross a boundary come from [the schemas](../schemas/README.md). Change the schema, then
  run `cargo xtask codegen`.
- A change to a public API needs its docs changed and a changeset, from `pnpm changeset`.
- New features come with tests.

Keep pull requests small, and say in each what you ran.

## The website

`apps/site` draws [qordia.app](https://qordia.app), and its pages are the files in this folder. To
see your changes:

```sh
pnpm -r --if-present run build:wasm
pnpm --filter @qordia/site dev
```

## Found a security hole?

Please don't open an issue. [Report it privately](https://github.com/qordia/qordia/security/advisories/new).

## Licence

Qordia is under the MIT licence or Apache 2.0, as you choose. Unless you say otherwise, what you
contribute is under both, with no other terms.
