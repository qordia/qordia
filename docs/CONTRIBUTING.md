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

To work on Qordia itself, build the runtime from source. The first build takes a while.

You need, beside Node.js:

- [pnpm](https://pnpm.io) 11.
- [Rust](https://rustup.rs). It installs the version the repository asks for by itself.
- What Tauri needs on Windows: the Microsoft C++ Build Tools and WebView2, which Windows 11 has. See
  [Tauri's prerequisites](https://tauri.app/start/prerequisites/).
- [Strawberry Perl](https://strawberryperl.com), to build the library that encrypts a desk's file. In
  Git Bash, also set `OPENSSL_SRC_PERL=C:/Strawberry/perl/bin/perl.exe`, as it finds a Perl of its own
  first, which does not work here.

```sh
git clone https://github.com/qordia/qordia.git
cd qordia
pnpm install
pnpm dev
```

A blotter and a chart open, with the dock. Click a trade in the blotter, and the chart turns to it.
Press a trade's **Chart** button, and the desk asks whether the chart or the price ladder should
open it.

To see a channel at work, click the red dot in the chart's title bar and pick **Channel**, then
Channel 2; on macOS, turn on "Show the channels" in the dock's settings, click the red ring beside the
chart in the dock and pick channel 2. Click another trade. The chart stays where it is. Put it back on
channel 1, and it follows the blotter again.

### A desk of your own, on a runtime from source

Put this in a folder as `qordia.json`, beside a folder `customers` with an `index.html` in it:

```json
{
  "$schema": "https://qordia.app/schemas/platform-manifest.v1.json",
  "platform": {
    "id": "acme-support",
    "name": "Acme Support",
    "startWorkspace": "support"
  },
  "apps": [
    { "appId": "customers", "title": "Customers", "type": "web",
      "details": { "url": "customers/index.html" } },
    { "appId": "orders", "title": "Orders", "type": "web",
      "details": { "url": "https://orders.example" } }
  ],
  "workspaces": [
    { "id": "support", "title": "Support",
      "apps": [{ "appId": "customers" }, { "appId": "orders" }] }
  ]
}
```

Stop the example desk with Ctrl+C, since Windows cannot replace a program that runs. Build the
runtime once, then give it the file:

```sh
pnpm --filter @qordia/shell tauri build --debug --no-bundle
target/debug/qordia-shell --dev --manifest C:/desks/support/qordia.json
```

`--dev` adds the inspector, which shows every message between the apps. If the manifest has a
mistake, the runtime says where it is and how to fix it.

For the checks you also need:

```sh
cargo install cargo-deny cargo-machete cargo-vet cargo-llvm-cov wasm-pack
```

## Before you open a pull request

```sh
cargo xtask check --except miri
pnpm lint
pnpm test
```

The first runs the gates that CI does: formatting, lints, which crate may depend on which, licences,
their texts, advisories, the audits of each crate, copied code, tests and coverage. A crate you add or update
fails `vet` until it is audited or exempted ([dependencies](security/releases.md#dependencies)).
`cargo xtask check deps clippy` runs only the ones you name. Miri, which looks for undefined
behaviour, needs a nightly toolchain and half an hour, so leave it to CI.

- Read [the engineering standards](ENGINEERING_STANDARDS.md). Functions stay under 60 lines, nothing
  recurses, and no code outside tests may panic.
- A change to the crates, or to which depends on which, needs a [decision record](adr/README.md)
  first.
- Types that cross a boundary come from [the schemas](../schemas/README.md). Change the schema, then
  run `cargo xtask codegen`.
- A change to a public API needs its docs changed and a changeset, from `pnpm changeset`.
- New features come with tests.

Keep pull requests small, and say in each what you ran. CI sends what the tests cover to
[Codecov](https://codecov.io/gh/qordia/qordia), which only shows it: the floors that fail are in
`crates/xtask/src/layers.rs` and `vitest.config.ts`.

## The website

`apps/site` draws [qordia.app](https://qordia.app), and its pages are the files in this folder. To
see your changes:

```sh
pnpm -r --if-present run build:wasm
pnpm --filter @qordia/site dev
```

## Making a release

For maintainers. A release is the version in `packages/cli/package.json`, which the runtime and
`create-qordia` share ([ADR 0021](adr/0021-releases-and-updates.md)).

1. Run `pnpm version-packages`, which applies the changesets, copies the version into
   `Cargo.toml` and into the manifests of Qordia's own modules, which ship with the runtime, and
   bundles those again. Merge that in a pull request. A pre-release goes `0.1.0-rc.0`, `0.1.0-rc.1`,
   then `0.1.0`: run `pnpm changeset pre enter rc` before the first, add a changeset for each one
   after it, and run `pnpm changeset pre exit` before the release.
2. Once CI passes on `main`, tag that commit `v<version>` and push the tag. The Release workflow
   builds the runtime, the launcher and the MSIs on each platform.
3. Approve its two jobs: one signs the runtime, in the `release-signing` environment, and the other
   publishes the GitHub release and the npm packages, in `release`, once every file is attested and
   `gh attestation verify` accepts the attestations. Then it pushes the images and the chart to
   GHCR, lists `@qordia/mcp-server` in the MCP Registry, and runs the quick start from npm on
   runners with no Rust.
4. A pull request that changes `release.yml`, `tools/release` or the launcher builds and signs a
   release with a key made for the run, and tries publishing it with npm's dry run, which publishes
   nothing. So does running the workflow by hand, which on `main` also attests the release and
   checks the attestations. A release that adds an npm package needs its first version published
   by hand first ([How releases are signed](security/releases.md#setting-it-up)).

The release key that signs each release's statement is in AWS KMS, and the signing job reaches it
through the role and key that the variables `AWS_ROLE_ARN` and `QORDIA_RELEASE_KMS_KEY` of the
environment `release-signing` name ([How releases are signed](security/releases.md)). Its public
part, and the next key's, are in `packages/cli/runtime-keys.json`, which the CLI and the launcher
trust, and the workflow refuses a key that file does not hold, and a tag unless it holds the next
key. To withdraw a version with a known hole, add it to `tools/release/withdrawn.json` before the
next release: launchers that verify that release no longer choose it.

## Report a bug, or ask for something

[Open an issue](https://github.com/qordia/qordia/issues/new), once you have looked through
[those already there](https://github.com/qordia/qordia/issues?q=is%3Aissue). For a bug, say which
version of Qordia and which operating system you have, what you did, and what happened. Issues are
public, so leave out the zip of [diagnostics](telemetry.md#diagnostics), which names you and your
computer.

## Found a security hole?

Please don't open an issue. [Report it privately](https://github.com/qordia/qordia/security/advisories/new).

## Licence

Qordia is under the MIT licence or Apache 2.0, as you choose. Unless you say otherwise, what you
contribute is under both, with no other terms.
