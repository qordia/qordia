# 0019: The local bridge, programs outside the desk and extensions

- Status: accepted
- Date: 2026-12-17
- Milestone: M7
- Changes: the build plan's M7 tasks (secrets per run in place of one-time tokens, and the shape of
  `extensions[]`)

## Context

M7 lets programs outside the desk take part in it: services and scripts in Node.js on
`@qordia/node`, programs in any language, and extensions, whose programs the desk starts itself. They
must reach the same desktop agent as windows, through the one FDC3 codec, with the same identity
and permission checks, and an app developer must still need nothing but Node.js.

FDC3 3.0 defines the Desktop Agent Communication Protocol (DACP), the messages between an app and
its agent, but no way for a program outside a browser to find an agent and join it. A draft of FDC3's
WebSocket Connection Protocol (WSCP, finos-labs/fdc3-java-api pull request 8) does, and FDC3 has not
adopted it yet.

## Decision

### The bridge

`qordia-adapter-bridge` is a second `Transport` for the same agent: a WebSocket on 127.0.0.1, with a
port of the system's choosing, speaking DACP. Its hello and answer follow the WSCP draft
(`WSCPApplicationConnect` with a `sharedSecret`, `WSCPDesktopAgentConnect`, `WSCPConnectFailed`,
`WSCPGoodbye`). The docs say it follows a draft. Qordia's own calls travel as `qordiaCallRequest`,
`qordiaCallResponse` and `qordiaEvent`, with the schemas of `schemas/ipc/qordia/`.

- **Secrets per run, not one-time tokens.** The plan had the runtime write a one-time token. A
  program that reconnects, as `@qordia/node` does after a sleep or a restart of the desk, would then
  need a new token each time. So the desk makes one secret for each app of `type` `other` each time it
  starts, and writes them in a file only the user can read:
  `<local data>/app.qordia.desktop/bridge/<desk id>.json`, with the port and the desk's process id. It
  keeps only their SHA-256 hashes. The secret says which app the program is, and the user's roles
  and the app's `permissions` decide the rest, as for a window.
- **A program the desk starts gets a secret of its own**, in `QORDIA_BRIDGE_SECRET`, with the URL in
  `QORDIA_BRIDGE_URL`. The adapter's `Launcher`, the `Processes` port, makes it. It is good for one
  join, while the program runs, and for the user it was started for.
- **Errors ride on close codes:** 4000 plus the HTTP status nearest the error's code, such as 4401 for
  `unauthenticated`, with the reason in the close frame. `@qordia/node` turns them into the same
  typed errors as the browser SDK.
- **Browsers are kept out.** The bridge refuses any upgrade with an `Origin` header, or with a `Host`
  other than its own address. Node.js's WebSocket sends no `Origin`.
- **Two caps, from `limits.rs`:** 64 programs that have joined, and 64 connections that have not sent
  their hello yet, so that connections which never greet take no place from programs. The agent caps
  its instances apart from the window cap.
- **What a program may call** is a list of its own: state, events, tokens, the user, and asking the
  user to choose an intent's handler. It has no window, so nothing about windows, the screen or the
  desk's look. It does not get the session: it learns of sign-out when its connection ends.
- **The file goes with the desk.** A desk removes its file as it ends. A desk that crashed leaves it,
  and the next start of the desk removes it before it opens the bridge. `@qordia/node` checks that the
  file's process still runs.
- **Apps of `type` `other` are not launchable.** The desk shows them, and FDC3 lists them, but it
  never starts them: their programs start themselves.
- **Policy closes it.** `BridgeEnabled` set to 0 opens no port and writes no file, so no extension
  starts. The audit records `bridge.connected` and `bridge.rejected`, with the error's code and never
  the secret.

### `@qordia/node`

`connect({ appId })` reads the bridge files to find the running desk with that app. Its `fdc3` is the
browser SDK's own agent, made by `createDesktopAgent` of `@qordia/sdk-fdc3` on a link to the socket,
so the two cannot drift apart. It joins again after a drop, from half a second to at most 30 seconds
between tries, for as long as it runs, and puts back its channels and listeners. A program the desk
started does not join again: it hears `closed`, and should end.

### Extensions

- **An extension is a module with `process`** in place of `main`: `process.node`, a script that the
  desk runs on its own Node.js, or `process.bin`, a binary for each platform, keyed by Node.js's
  names for them (`ProgramPlatform` in the module manifest's schema). The plan had a manifest entry
  `{ "package": "@acme/excel-bridge" }`. An entry of `extensions[]` has the shape of one of
  `modules[]`, `{ "source", "roles" }`, so that they share the loader, policy and roles.
- **Where a program comes from.** An extension's package comes only from `node_modules` next to the
  desk's manifest, or from a folder inside the desk's own. A binary is never looked for above the
  desk's folder. A desk from a URL has no extensions.
- **Binaries come in npm packages for each platform,** which the extension lists as optional
  dependencies, the pattern esbuild uses: npm installs only the one for this computer. `qordia
  extension pack`, which the plan did not have, writes those packages. The templates in `templates/`
  publish them from GitHub Actions.
- **Supervision.** The desk starts each extension of its user once the bridge is open, and stops them
  when the user signs out. It starts one again when its program ends, does not join within 15 seconds,
  or runs on 5 seconds after its connection ended: after 1, 2 and 4 seconds, at most 3 times in 10
  minutes. Then it leaves it stopped until the desk starts again, and audits `extension.stopped`.
- **Extensions run while the desk is locked,** as services keep running behind a locked screen.
- **An extension declares no intents.** Its program adds intent listeners like any app, and FDC3
  routes raised intents to them. `findIntent` does not list it, as nothing in a directory says what
  it handles.

### A desk without windows

`--headless` runs the agent, the bridge and the extensions and shows nothing: no window, no webview,
no splash, no tray, no notifications (they go to the log) and no dialog (failures go to stderr). It
opens no layout and saves none, so the user's layouts stay as they were. Windows' watcher does not
watch it, since the script that runs it ends it by ending its process. Its agent starts no app,
so intents go only to the programs that run, and nobody picks among them, so a raise that more
than one handles is cancelled at once. A desk that would wait for a person does
not start headless: one with `auth`, one from a `qordia://` link, and one with nothing to do,
without an app of `type` `other` or an extension, or whose bridge cannot open. Nor does one whose
modules intercept broadcasts: they do so in their pages, so its programs' broadcasts would go
uninspected, and a desk that lists them means each broadcast to be.

### Conformance

The FDC3 3.0 conformance suite also runs over the bridge: its tests, bundled unchanged, run in
Node.js as `Conformance1` of `type` `other`, and its mock apps open in windows as before. Only
`getAgent` differs, giving the agent of `@qordia/node`. The manual test `ChannelChangedEvent` does not
run there: a user changes an app's user channel in the dock, which shows windows, and a program has
none.

## Consequences

- A Node.js program needs `npm i @qordia/node` and nothing else, and a program in another language
  needs a WebSocket client and JSON.
- A secret in the bridge file is good until the desk ends, not for one use. Anything that runs as the
  user can read the file, as it can read the user's other files; the secret gives it no more than the
  app's permissions.
- A program the desk started that ignores the end of its connection outlives a desk that crashed:
  the runtime puts its programs in no job object. The templates end with their connection.
- An extension that fails too often stays stopped until the desk starts again.
- If FDC3 adopts a WebSocket connection protocol that differs from the draft, the bridge's hello
  changes with it, and the DACP messages after it do not.
