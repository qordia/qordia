# 0020: The zero-compile CLI, the signed runtime and packaging

- Status: accepted
- Date: 2026-12-17
- Milestone: M8
- Changes: the build plan's M8 tasks (the runtime is a folder, the trusted keys ship in the CLI, the
  Node.js floor for downloads, and what each packaging mode refuses)

## Context

An app developer gets a desk running with Node.js alone: no Rust, no C++ build tools, nothing
compiled. So the CLI must bring the runtime, a program Qordia built, onto their computer, and from
there onto their users'. A program that arrives over npm, a company's mirror or a proxy can be
changed on the way, and the CLI is the last thing that sees it before it runs. And whatever the CLI
checks, the runtime checks too, so the two must not disagree.

## Decision

### The runtime is a signed folder

- **A folder, not a binary.** On Windows the runtime is `qordia-shell.exe` with Qordia's own modules
  in `modules/@qordia/`; on macOS it is `Qordia.app`, as Tauri finds its resources in
  `Contents/Resources` there. Both ship as the files of a folder.
- **One signed statement per release.** `qordia-runtime-<version>.json`
  (`schemas/runtime-release.v1.json`) lists, for each platform, each file's path, size, SHA-256 and
  whether it runs, and the program. Its detached ES256 JSON Web Signature is the format `qordia
  manifest sign` writes, with the header `qordia.runtime` naming the version, marked critical. A
  desk's signature, marked with `qordia.url`, is refused as a release, and a release's as a desk.
- **The keys are in the CLI.** `@qordia/cli` holds the public keys it trusts, by `kid`, in
  `runtime-keys.json`, so a mirror cannot change them and a new key can come before the old one goes.
  Nothing overrides them. `QORDIA_RUNTIME_MIRROR` changes only where the bytes come from. A CLI whose
  `runtime-keys.json` holds no key, as before the first release, trusts none, and says how to run a
  runtime built from source instead: `qordia dev --runtime <program>`, which checks nothing.
- **Where it comes from, in order:** the cache, `<user cache>/runtimes/<version>/<platform>/`; the
  npm package `@qordia/runtime-<platform>`, which npm installs beside the CLI as an optional
  dependency, the way esbuild ships its binaries; and a download from the GitHub release or the
  mirror, `v<version>/`.
- **The same checks wherever it comes from:** the signature first, then the version the header names
  and the statement's, then exactly the files listed, each of its size and hash, before the folder
  is renamed into the cache. The release `.tgz` is read by the bounded reader modules use, with the
  runtime's own limits (`RuntimeFiles`, `RuntimeBytes`). Each start checks the signature of the
  kept runtime and the size of each file again; `qordia doctor` and `qordia package --installer`
  hash each file again too, and a kept runtime that fails is fetched and checked again in its place.
- **The checks are the runtime's own code.** `qordia-adapter-cli-wasm` compiles `qordia-policy`'s
  release check, `qordia-modules`' `.tgz` reader and `qordia-manifest`'s rules to WebAssembly for
  the CLI, as `qordia-adapter-theme-wasm` does for themes. No rule is written twice in TypeScript.
- **A desk names its runtime.** `runtime.version` in the manifest is one version, exactly. A runtime
  of another version that opens the desk logs a warning and runs it, so a desk is never locked out by
  a runtime it did not name; machine policy (`AllowedRuntimeVersions`) is what refuses.
- **Downloads go through the computer's network.** With `https.Agent({ proxyEnv })` and the system's
  certificate authorities from `tls.getCACertificates('system')`, a download works behind a proxy
  that inspects TLS. Those need Node.js 22.21 or 24.5, so a download on an older Node.js says so. The
  CLI itself asks for Node.js 22.12, so a runtime that npm installed still runs there.

### Two ways to package a desk

- **Shared (the default).** `qordia package` writes `dist/web`: the manifest byte for byte, which keeps
  its signature, and each file and folder of the desk it names. It reads the desk as the runtime would
  from where it will be published, so it refuses what would not open there: extensions, a module
  folder without `permissions`, an npm package other than Qordia's own modules (nothing installs it
  beside a desk on a web server), and an app that is not built. It leaves out what npm installed
  in a folder, and dotfiles such as `.env`. `--url` prints the `qordia://launch?manifest=` link and
  writes `.url` and `.webloc` shortcuts; `--key` signs the desk for that URL. A folder the command
  writes holds `.qordia-package`, and it empties a folder only when it has that file or nothing, so
  `--out` never empties a desk.
- **Installer.** `qordia package --installer` copies the verified runtime and puts the desk in the
  folder `desk` of the runtime's resources, which the shell searches after the binary's folder on
  every system: the program's folder on Windows, and `Contents/Resources` on macOS. Not beside the
  program, though the runtime still finds a desk there: on Windows the resources are that folder,
  and a desk's `./modules/x` there would be inside the runtime's own `modules/`, which machine policy
  trusts as pinned, so `RequireModuleIntegrity` would not see it. On Windows, resedit gives the program the desk's name and
  icon (its file keeps its name, so nothing that finds the program by its name changes), and
  NSIS makes a setup program that installs for the user alone, with no administrator and no
  `qordia://` registration. NSIS comes from the PATH or its own folder, or NSIS 3.13 is downloaded
  once and checked by its pinned SHA-256, then unpacked with Windows' own `tar`. On macOS, `plutil`,
  `sips`, `codesign` (ad hoc) and `hdiutil` make a disk image. Both are made on the system they are
  for. `--sign "<command {file}>"` runs the user's signing command on the program and the installer,
  as branding ends Qordia's signature of the program.

### The CLI

Commander, with a module per group of commands in `commands/`, over services that each own one
thing: finding the runtime, the desk's files, starting and stopping programs, and templates. Every
manifest problem is told as `file:line:column`, its fix and a link to its docs, from the JSON path
`qordia-manifest` reports. `create-qordia` is a wrapper that runs `qordia create`. Templates come from
`templates/`, one folder per framework over `app-common`, copied into the CLI's package as it is
built.

## Consequences

- An app developer never compiles, and the runtime they run is the one Qordia signed, or the CLI
  stops and says why.
- The production key does not exist yet; M8 ships `runtime-keys.json` empty, and CI signs with a key
  it makes for the run. The release key, its rotation and its storage are M9's (E7).
- An installer holds no extensions yet: a Node.js extension's packages are hoisted into the desk's
  `node_modules`, which an installer does not carry.
- macOS packaging is written but has not run on a Mac here; the CI job runs it.
- A desk someone puts beside the runtime's program by hand, as before M8, still has its
  `./modules/` inside the runtime's own on Windows, so policy trusts them as Qordia's. That was so
  before this decision, and is left for a change of its own: the runtime could count as its own only
  the modules its release statement lists.
