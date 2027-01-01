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
| `qordia create [folder] [--template react\|vue\|svelte\|vanilla] [--no-install]` | Makes a desk with two linked apps, as `npx create-qordia` does, and the files [AI coding tools](ai-coding-tools.md) read. The folder's name is the desk's `platform.id`. |
| `qordia dev [--manifest <file>] [--runtime <program>]` | Opens the desk with each app on a Vite dev server, which reloads it as you change it, and the runtime's inspector. |
| `qordia run [--manifest <file or url>] [--headless]` | Opens the desk as its users see it, from what is built. `npm start` builds the apps first. |
| `qordia package [--url <url>] [--key <file>] [--out <folder>]` | Writes the desk for a web server, and the link and shortcuts that open it there ([below](#sharing-a-desk)). `npm run package` builds the apps first. |
| `qordia package --installer [--sign <command>]` | Writes an installer of the desk with its runtime, in the desk's name ([below](#an-installer)). |
| `qordia validate [--manifest <file>] [--policy <file>]` | Checks the manifest, and the manifests of the modules in the desk's folders, as the runtime does ([below](#checking-a-desk)). |
| `qordia doctor [--manifest <file>]` | Checks what desks need on this computer, and says the fix of what fails ([below](#checking-a-computer)). |
| `qordia diagnostics [file] [--manifest <file or url>]` | Writes the zip of [diagnostics](telemetry.md) a desk's support asks for, with no desk opened. |
| `qordia add app <name> [--template react\|vue\|svelte\|vanilla] [--no-install]` | Adds a web app, linked to the others over FDC3, from the template of its framework. |
| `qordia add app <name> --native <path>` | Lists a program on the computer as a [native app](native-apps.md) of the desk. |
| `qordia add module <name> [--no-install]` | Adds a web [module](modules.md), code the desk runs in a window of its own. |
| `qordia add extension <name> [--node\|--rust\|--dotnet] [--no-install]` | Adds an [extension](manifest.md#extensions), a program the desk starts, from a template. |
| `qordia add agent <name> [--template web\|node] [--provider ollama\|anthropic\|openai] [--no-install]` | Adds an [agent](agents.md) of your own, a page or a program, with the model it asks. See [write an agent](write-an-agent.md). |
| `qordia add agent <name> --client claude\|vscode\|cursor\|other [--install]` | Makes an MCP client, such as Claude Desktop, an [agent](agents.md) of the desk, and prints the settings that have it use the desk, or writes them. See [use the desk from an MCP client](mcp.md). |
| `qordia add copilot [--provider ollama\|anthropic\|openai] [--no-install]` | Installs [Qordia's copilot](copilot.md) and lists it in the desk, with the model it asks. |
| `qordia remove agent <name>` | Takes an agent out of the desk, and out of the clients' settings. The code of one of your own stays, and so does the copilot's package. |
| `qordia key set\|remove <endpoint> [--manifest <file or url>]` | Keeps the key of a [model or MCP server](gateway.md#keep-a-key) of the desk's agents in the user's keyring, or forgets it. |
| `qordia add theme <package>` | Checks a theme from npm, installs it and names it in the manifest. See [themes](theming.md). |
| `qordia theme validate\|new\|preview` | Checks, starts and shows a theme. See [themes](theming.md). |
| `qordia manifest keygen\|sign` | Makes the key and the signature of a [signed desk](policy.md). |
| `qordia audit verify` | Checks that nobody changed the runtime's audit files. See [audit](telemetry.md). |
| `qordia verify <files...> [--source-ref <ref>] [--bundle <file>]` | Checks that Qordia's Release workflow built each file, such as an MSI, as its signed provenance says, and lists the SBOMs that describe it. See [checking a download](security/releases.md#checking-a-download). |
| `qordia storage serve --provider <package> [--listen <host:port>]` | Runs the [storage service](storage-server.md) the desk installs, with a provider package's database. |
| `qordia storage test <url> [options]` | Runs the [Storage Protocol tests](storage-server.md#option-b-your-own-service) against any storage service. |
| `qordia extension pack` | Writes the npm packages of an extension's binaries. See [the bridge](bridge.md). |
| `qordia mcp [folder]` | Serves the desk in the folder, this one if none, to an AI coding tool over MCP: checks as `qordia validate` does, the schemas, the docs of its version and `qordia add`. See [AI coding tools](ai-coding-tools.md#qordia-mcp). |

Each command takes `--help`. Each reads the desk's `qordia.json` in the folder it runs in, unless
`--manifest` names another. A mistake in how a command is used exits with 2, and a command that
fails exits with 1 and says why.

## Developing a desk

`qordia dev` finds each app whose page is a file in a folder of the desk with a `package.json`,
such as `apps/watchlist/dist/index.html`, and starts that folder's Vite on a free port. It writes
`qordia.dev.json` beside the manifest, the same file with those apps' URLs on their dev servers,
and opens the desk from it. Each URL keeps its own line, so what the runtime says of a line of
`qordia.dev.json` is of the same line of `qordia.json`. Apps on other URLs load from where they
are. Each module in a folder of the desk whose package has Vite is built as the desk starts, then
built again as it changes, and the desk, started with `--dev`, reloads it. Ctrl+C, or closing the
desk, stops it all.

`qordia add app blotter` writes `apps/blotter` from the template of its framework, React unless
`--template` names another. It lists the app in the manifest's `apps`, with the page its build writes,
`apps/blotter/dist/index.html`, and in its `interop` the context that the template shares,
`fdc3.instrument`, which decides what the desk's [agents](agents.md) may read.

`qordia add module channel-log` writes `modules/channel-log`, a web module that Vite builds into
`dist/index.js`, with the id `<desk id>.channel-log`, and lists it in the manifest's `modules`. A
manifest with no `modules` has Qordia's own, so the command lists those first, and the desk keeps its
dock and launcher. Each command then installs the desk's packages, and the desk's `npm run build`
builds them with the rest.

`qordia add extension pricer --node` writes `extensions/pricer` from the template in Node.js: a
program that answers the intent `GetPrice` with `@qordia/node`, with nothing to compile. Its
module's id is the desk's id and its name, such as `my-desk.pricer`, and the manifest's
`extensions` lists it. With `--rust` or `--dotnet`, the extension is a program to build with
`cargo build --release` or `dotnet publish -c Release -o publish`, and its template has a workflow
that publishes its binaries to npm, so its users need no compiler: see
[the bridge](bridge.md#programs-the-desk-starts).

## Checking a desk

`qordia validate` reads the manifest as the runtime does, and the `qordia-module.json` of each
module and extension in a folder of the desk, and tells each problem where it is, with its fix and
the docs of the field:

```text
qordia.json:12:24: apps[1].details.url: `http://prices.acme.example/` is not https or http on localhost
  fix: use https, or http://localhost for a local dev server
  see https://qordia.app/docs/manifest#apps
```

It exits with 1 when there is a problem, so a desk's CI can run it. `qordia package` checks the same,
and refuses a desk with a problem, and `qordia mcp`'s `validate` gives the same text to an
[AI coding tool](ai-coding-tools.md).

`qordia validate --policy policy.json` reads a file of [machine policy](policy.md) as the runtime
reads the computer's, tells each problem in it, such as a setting Qordia does not have, and says
what each setting it sets does, in the words of `schemas/policy.v1.json`.

## Checking a computer

`qordia doctor` says what desks need on this computer, and whether it is there:

- Node.js, and whether it downloads through the proxy `HTTPS_PROXY` names, trusting the
  computer's certificate authorities: Node.js 22.21 or later, or 24.5 or later.
- The proxy downloads go through, with any user and password in it left out, and how many
  certificate authorities they trust.
- WebView2, on Windows, which shows the desk's windows, and whether it is the
  [minimum](platforms.md#webview2) or later, as the runtime checks it.
- The runtime the desk names, which it takes from npm or downloads if the cache lacks it, checked
  as [below](#the-runtime).
- The desk's manifest, if there is one, as `qordia validate` checks it.
- The program of each [native app](native-apps.md) of the desk: the runtime says where it found it, or why it
  cannot start, such as that policy does not allow it. `qordia validate` cannot tell, as the computer that
  runs your CI rarely has the program.

It says the fix of each that fails, and exits with 1 if one does.

`qordia diagnostics` runs the runtime the desk names with `--diagnostics`, which writes the zip of
[diagnostics](telemetry.md#diagnostics) that those who support a desk ask for, and opens no desk, so
it works when the desk does not start. It prints the runtime's answer: where the zip is, or why it
could not write it.

## Sharing a desk

Users who have the Qordia runtime open a desk from a web server. `qordia package` writes it into
`dist/web`: the manifest as it is, byte for byte, and each file and folder of the desk it names,
such as the apps' built folders, its icon and its modules' folders, without what npm installed in
them or their dotfiles, such as `.env`. Publish the folder as it is. Its `.qordia-package` marks
it as one the command wrote: the command empties a folder to write it again only when it has that
file, or nothing, so `--out` never empties a folder of yours.

```sh
npm run package -- --url https://desks.acme.example/trading/
```

With `--url`, it prints the link that opens the desk from there,
`qordia://launch?manifest=https%3A%2F%2Fdesks.acme.example%2Ftrading%2Fqordia.json`, and writes
beside the folder the shortcuts that open it: `<id>.url` for Windows and `<id>.webloc` for macOS.
With `--key`, a key from `qordia manifest keygen`, it signs the desk for that URL too, for
computers whose [policy](policy.md) opens only signed desks.

It checks the desk as the runtime would read it from the web server first, and refuses one that
would not open there, saying where and how to fix it:

- extensions, as a desk from a URL has none;
- a module from a folder of the desk without its `permissions`, as from a URL its manifest could
  change after the desk listed it;
- an npm package other than Qordia's own modules, as nothing installs it beside the desk. Pin its
  `.tgz` with its `integrity` instead, or copy it into a folder of the desk;
- a page that is not built yet: `npm run package` builds the apps first.

## An installer

`qordia package --installer` writes an installer of the desk with the runtime it names, for the
system it runs on, with nothing compiled:

- On Windows, `dist/<id>-setup.exe` installs the desk for the user alone, with no administrator,
  into `%LOCALAPPDATA%\Programs\<id>`, adds it to the Start menu and to the apps Windows can
  remove, and opens nothing else. Its uninstaller deletes the files it installed, and a folder
  only once it is empty, so nothing else in the folder the user chose goes with them. The
  runtime's program shows the desk's name and its `platform.icon`. The CLI makes it with NSIS:
  `makensis` on the PATH or where NSIS installs it, or else NSIS 3.13, which it downloads once and
  checks by its SHA-256.
- On macOS, `dist/<id>.dmg` holds the runtime's app, named and drawn as the desk, with the desk in
  its resources. The CLI makes it with `plutil`, `sips`, `codesign` and `hdiutil`, which macOS has.

The desk is installed in the folder `desk` of the runtime's resources: the program's folder on
Windows, and the app's `Contents/Resources` on macOS. The runtime opens a desk there when nothing
names another. In a folder of its own, its modules stay apart from the runtime's own, so
[machine policy](policy.md#modules) treats them as any desk's. An installer holds no extensions
yet, and refuses npm packages, as for a web server. The CLI writes what it packs in
`dist/installer`, and the installer beside it.

The installer is not signed, so SmartScreen and Gatekeeper warn its users. `--sign` takes the
command that signs a file, with `{file}` where its path goes, and runs it on the runtime's program
and on the installer, such as `--sign "signtool sign /a /fd sha256 /tr http://timestamp.acme.example
{file}"` on Windows, or `--sign "codesign --force --deep --sign 'Developer ID Application: Acme'
{file}"` on macOS. Its name and icon change the runtime's program, so Qordia's signature of it no
longer holds, and yours takes its place.

On macOS the keychain lets only the program that kept a key read it without asking the user. A desk
that ran on the computer before, as under `qordia dev`, kept its key from the runtime's own app, so
macOS asks the user before the installed desk of the same id reads it.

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
- A statement may list the versions it withdraws, as a hole is known in them, each older than its
  own. The CLI checks the list; it still runs a withdrawn version a desk pins.

A runtime that fails is not kept, and the command stops with why:

```text
qordia run: the Qordia runtime 0.4.2 for win32-x64 failed verification: its signature is not of
its statement. It was changed after it was signed, so it is not run. ...
```

Each start checks the signature of the runtime in the cache, and that its folder holds only the files
the statement lists, each of its size. If not, the runtime is fetched and checked again.

Downloads go through the computer's proxy, as `HTTPS_PROXY`, `HTTP_PROXY` and `NO_PROXY` name it,
and trust the computer's certificate authorities as well as Node.js's own, so they work behind a
proxy that inspects TLS. That needs Node.js 22.21 or later, or 24.5 or later. An older Node.js
says so, and still runs a runtime npm installed. A proxy that wants a password takes it in its URL,
such as `HTTPS_PROXY=http://user:password@proxy.acme.example:8080`. Node.js cannot sign in to a
proxy as the Windows user, with Kerberos or NTLM, as the runtime does.

To run a runtime you built from source, give it to `qordia dev`: `qordia dev --runtime
target/debug/qordia-shell.exe`. It is not checked.
