# The qordia CLI

`qordia` makes, runs and checks desks with Node.js alone. Nothing is compiled: the CLI downloads
the Qordia runtime, a signed program that runs any desk, and checks its signature before it runs
it. It needs Node.js 22.12 or later.

```sh
npx create-qordia my-desk
cd my-desk
npm run dev
```

`create-qordia` asks for the framework of the desk's apps, React, Vue, Svelte or plain
JavaScript, unless `--template` names it. It writes the desk with two apps linked over
[FDC3](fdc3.md), installs its packages with npm, and `npm run dev` opens it: pick an instrument in
one app, and the other shows it. The desk lists `@qordia/cli` among its packages, so `npx qordia`
in its folder runs the CLI of its version.

## Commands

| Command | What it does |
|---|---|
| `qordia create [folder] [--template react\|vue\|svelte\|vanilla] [--no-install]` | Makes a desk with two linked apps, as `npx create-qordia` does. The folder's name is the desk's `platform.id`. |
| `qordia dev [--manifest <file>] [--runtime <program>]` | Opens the desk with each app on a Vite dev server, which reloads it as you change it, and the runtime's inspector. |
| `qordia run [--manifest <file or url>] [--headless]` | Opens the desk as its users see it, from what is built. `npm start` builds the apps first. |
| `qordia add extension <name> [--node\|--rust\|--dotnet] [--no-install]` | Adds an [extension](manifest.md#extensions), a program the desk starts, from a template. |
| `qordia add theme <package>` | Checks a theme from npm, installs it and names it in the manifest. See [themes](theming.md). |
| `qordia theme validate\|new\|preview` | Checks, starts and shows a theme. See [themes](theming.md). |
| `qordia manifest keygen\|sign` | Makes the key and the signature of a [signed desk](policy.md). |
| `qordia audit verify` | Checks that nobody changed the runtime's audit files. See [audit](telemetry.md). |
| `qordia extension pack` | Writes the npm packages of an extension's binaries. See [the bridge](bridge.md). |

Each command takes `--help`. Each reads the desk's `qordia.json` in the folder it runs in, unless
`--manifest` names another. A mistake in how a command is used exits with 2, and a command that
fails exits with 1 and says why.

## Developing a desk

`qordia dev` finds each app whose page is a file in a folder of the desk with a `package.json`,
such as `apps/watchlist/dist/index.html`, and starts that folder's Vite on a free port. It writes
`qordia.dev.json` beside the manifest, the same file with those apps' URLs on their dev servers,
and opens the desk from it. Each URL keeps its own line, so what the runtime says of a line of
`qordia.dev.json` is of the same line of `qordia.json`. Apps on other URLs load from where they
are. Ctrl+C, or closing the desk, stops it all.

`qordia add extension pricer --node` writes `extensions/pricer` from the template in Node.js: a
program that answers the intent `GetPrice` with `@qordia/node`, with nothing to compile. Its
module's id is the desk's id and its name, such as `my-desk.pricer`, and the manifest's
`extensions` lists it. With `--rust` or `--dotnet`, the extension is a program to build with
`cargo build --release` or `dotnet publish -c Release -o publish`, and its template has a workflow
that publishes its binaries to npm, so its users need no compiler: see
[the bridge](bridge.md#programs-the-desk-starts).

## The runtime

A desk names the runtime it is made for in its manifest:

```json
"runtime": { "version": "0.4.2" }
```

The version is exact: not a range, and not a tag. `qordia create` writes the CLI's own, and a desk
that names none runs on the CLI's. A runtime of another version that opens the desk logs a
warning, and runs it.

The CLI finds the runtime in its cache first: `%LOCALAPPDATA%\Qordia\Cache` on Windows,
`~/Library/Caches/Qordia` on macOS, and `$XDG_CACHE_HOME/qordia` on Linux, or the folder
`QORDIA_CACHE_DIR` names. Otherwise it takes it from the npm package npm installed beside the CLI
for this computer, such as `@qordia/runtime-win32-x64`, when its version is the one wanted. Or
else it downloads it from the release on GitHub, or from a mirror that `QORDIA_RUNTIME_MIRROR`
names: a folder on a web server, or a `file:` URL, that holds the release's files as the release
does, in `v<version>/`.

Wherever it comes from, the runtime is checked before it is kept:

- The release's statement, `qordia-runtime-<version>.json`, names each of the runtime's files with
  its size and SHA-256 hash, for each platform. Its signature is an ES256 JSON Web Signature by a
  key the CLI trusts. The CLI's package holds those keys, so a mirror cannot change them.
- The signature names the version it was made for, and so does the statement: both must be the
  version wanted, so an older release cannot pass for a newer one.
- The runtime's folder must hold exactly the files the statement lists, each of its size and hash.

A runtime that fails is not kept, and the command stops with why:

```text
qordia run: the Qordia runtime 0.4.2 for win32-x64 failed verification: its signature is not of
its statement. It was changed after it was signed, so it is not run. ...
```

Each start checks the signature of the runtime in the cache and the size of each of its files.

Downloads go through the computer's proxy, as `HTTPS_PROXY`, `HTTP_PROXY` and `NO_PROXY` name it,
and trust the computer's certificate authorities as well as Node.js's own, so they work behind a
proxy that inspects TLS. That needs Node.js 22.21 or later, or 24.5 or later. An older Node.js
says so, and still runs a runtime npm installed.

To run a runtime you built from source, give it to `qordia dev`: `qordia dev --runtime
target/debug/qordia-shell.exe`. It is not checked.
