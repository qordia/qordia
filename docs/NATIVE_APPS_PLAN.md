# Qordia native apps track (NA1 to NA7)

Added 28 Dec 2026, against `qordia/qordia` at `7c4f5b8` (after AI5). It lets a desk start native programs, such as a WPF blotter, Excel or an in-house C++ tool, and gives them the same interop that web apps have. It adds to `docs/BUILD_PLAN.md` and changes no finished milestone.

NA7, added the same day, is an optional way for apps to call each other directly, for when FDC3 does not fit.

## How to use this file

1. Save it in the repo as `docs/NATIVE_APPS_PLAN.md`.
2. Paste "CLAUDE.md addition", near the end, into the repo's `CLAUDE.md`.
3. Run the milestones one at a time, as before: paste the prompt in plan mode, approve the design, let it build.

## What you have, and what is missing

M7 already built most of the integration half. A program in any language can join a desk over the local bridge (a WebSocket on 127.0.0.1, FDC3's own messages) and broadcast, listen, and raise and handle intents. The bridge is Qordia's IPC, so this plan does not add a second one.

| Need | Today | Milestone |
|---|---|---|
| Native program joins FDC3 | Yes, as an app of `type` `other` | Reused |
| Desk starts a native app | No. `other` apps "start themselves", and only extensions are started | NA1 |
| An intent or `fdc3.open` starts one, with its context | No | NA2 |
| A program that knows nothing of FDC3 gets a context | No | NA2, as start arguments |
| Its windows are in the dock and in saved layouts | No | NA3 |
| .NET developers have a client library | No. The .NET template writes the wire messages by hand | NA4 |
| A program nobody can change takes part both ways, such as Excel | Only through a hand-written extension that joins as itself, not as the app | NA5 |
| Named pipes | No | NA6, only if needed |
| One app calls a function in another, outside FDC3 | No. Apps would dress it up as an intent | NA7, optional |

## Three levels of integration

A desk's author picks one for each app. Each works without the ones below it.

| Level | What the program's developer does | What it gets |
|---|---|---|
| **1. Started** | Nothing | Dock, launcher, layouts, and a context as arguments when it starts |
| **2. Connected** | Adds the .NET or Node.js client, or speaks the bridge's messages | Full FDC3 3.0, state and tokens, like a web app |
| **3. Adapted** | Nothing. Someone writes an adapter, an extension that speaks the program's own API (COM, a pipe, a file) | FDC3 through the adapter, under the app's own name |

## Order

| Order | Milestone | Needs first | Size |
|---|---|---|---|
| 1 | NA1: Start native apps, safely | M7, E2, E4 (all done) | Medium |
| 2 | NA2: Intents, contexts and FDC3 for native apps | NA1 | Medium |
| 3 | NA3: Native windows in the dock and layouts | NA1 (saved app state needs NA2) | Large |
| 4 | NA4: The .NET client | NA2 | Medium |
| After the pilot | NA5: Adapters, with Excel as the first | NA2 | Large |
| Only if needed | NA6: Named pipe transport | NA2 | Small |
| Optional, any time | NA7: Services, direct calls between apps | M7 (done); its .NET part needs NA4 | Medium |

NA1 and NA2 together are the useful minimum. The track does not depend on AI6, so either can go first. NA7 does not need NA1 to NA3: web apps and Node.js programs can use it as soon as it is built, and native apps get it with NA2 and NA4. NA4 delivers the ".NET client" bullet of E11; leave that bullet, and point E11 here when you reach it.

## Rules for every native milestone

- **One `App`, one bridge, one FDC3 agent.** A native app is a manifest entry with an app id, roles, permissions and audit records like any other. No second identity, transport or process launcher (NA6's named pipe, if it is ever built, is the one exception). What crosses the bridge is FDC3's messages or Qordia's existing platform calls and events, and nothing else.
- **Pages never name a program.** They ask for an app id. Only the manifest says which file runs, and only policy widens where it may come from.
- **Never through a shell.** The runtime starts an `.exe` directly with a list of arguments. It refuses `.bat`, `.cmd`, `.ps1`, `.lnk` and every other script or shortcut.
- **A desk from the network runs nothing by default.** Its native apps start only if machine policy allows the program. Extensions are stricter still: such a desk has none.
- **The user's work comes first.** The desk asks a window to close, as clicking X does, so the program can offer to save. It never ends a native app's process unless the manifest says `closeWithDesk`.
- **Never elevate.** A program that needs administrator rights fails with an error that says so.
- **Records, not contents.** Audit records name the program, never its arguments, which may hold a context.
- **Windows first.** On macOS and Linux an app of `type` `native` is listed as unavailable until someone needs it there.
- **Zero compile** for desk authors: a native app is a manifest entry. Every limit is in `limits.rs`, with a boundary test.

---

## NA1: Start native apps, safely (needs M7, E2, E4)

**Goal:** a manifest entry puts a native program in the dock and launcher, and starting it is safe on a managed computer.

### Design

**Manifest.** `AppType` gains `native`, which FDC3's App Directory already defines, with its `details` of `path` and `arguments`. What AppD does not have goes in a `native` section, beside `window` and `agent`:

```json
{
  "appId": "risk",
  "title": "Risk Monitor",
  "type": "native",
  "details": { "path": "%ProgramFiles%\\Acme\\Risk\\Risk.exe", "arguments": "/desk london" },
  "categories": ["risk"],
  "native": { "instances": "one", "closeWithDesk": false }
}
```

- `details.path` is one of three things. An absolute path, which may start with `%ProgramFiles%`, `%ProgramFiles(x86)%` or `%LocalAppData%` and no other variable. A path relative to the manifest, for a desk opened from a file, which must stay in the desk's folder with links followed. Or a bare name such as `excel.exe`, looked up only in the `App Paths` key of `HKLM`: never the PATH, the current folder or `HKCU`, which a user's other programs can write to.
- `details.arguments` is AppD's single string. A bounded, pure parser splits it into a list by Windows' rules.
- `native.instances`: `many` (default) or `one`, where starting it again brings the running one to the front.
- `native.closeWithDesk`: whether it ends with the desk. `false` by default. If `true`, its windows are asked to close, and its process ends after 10 seconds.
- `session`, `protection`, `theme` and `agent` are refused, each with a fix. The desk cannot enforce them on another program's window.

**Policy.** Two keys in `schemas/policy.v1.json`:
- `NativeAppsEnabled`: when disabled, desks start no native apps.
- `AllowedNativeApps`: programs desks may start. An entry is a file, a folder ending in `\`, or `publisher:Acme Ltd`, the signer of a valid Authenticode signature. A publisher is the safer choice for folders that users can write to.

| Desk | `AllowedNativeApps` not set | Set |
|---|---|---|
| From a file on the computer, or a packaged desk | Starts what the manifest lists | Starts only what matches |
| From a URL or a `qordia://` link | Starts none, and says why | Starts only what matches |

There is no "run this program?" prompt. People learn to click those through, and IT cannot audit the habit.

**Starting it.** Extend the `Processes` port and its `Launcher`; do not write a second one. They need these changes, because they were made for extensions:
- `Program` gains a native variant with its arguments. It starts with its own window, so without `CREATE_NO_WINDOW`.
- `Launcher::start` needs an open bridge and always makes a secret. A native app starts without either, so `BridgeEnabled = 0` does not stop it.
- `Launcher::closed` kills every child. It must leave native apps running unless `closeWithDesk`.
- `Processes::ended` drains its list, and the extensions' tick ignores processes it does not know. One place must take each ended process and pass it to its owner.
- The cap on children is `Limit::Modules`. Native apps get their own.

**Which processes are the app.** Many programs start through a small launcher that exits at once. So each start gets a Windows job object, and the app runs while any process in the job does. `process-wrap` 11 has a safe API that creates the process suspended, puts it in the job and resumes it, and it does not kill on close unless told to. It uses Microsoft's `windows` crate, while we use `windows-sys`, so weigh that in the design step.

A program that hands over to a copy already running outside the desk, as Excel does, ends within seconds. The desk treats that as success, not as a crash. A native app that ends is never started again by itself.

**Who may start one.** The dock and launcher, `windows.open` with the existing `apps.launch` permission, and FDC3 from NA2. Nobody while the desk is locked, signed out or headless. Agents may not in NA1.

**Audit.** `app.launched` and `app.closed` as for other apps, and a new `app.rejected` with the program's path and the reason: not allowed, not found, bad signature, needs elevation.

### Approved design

Approved 31 Dec 2026. ADR 0031 has the reasons. Where this differs from "Design" above, this wins.

- **A desk from the network needs policy's trust too.** Its native apps start only if the computer's `AllowedNativeApps` matches and policy trusts the desk itself, through `AllowedManifestUrls` or a signature. The manifest also sets the arguments, so a desk nobody vouched for could give an allowed program its own code or file. A manifest on a share counts as from the network.
- **`AllowedNativeApps` may be set for the user too,** and narrows there. Only the computer's lets a desk from the network start anything.
- **Refused as well:** `window` on a native app, a native app in `workspaces` until NA3, UNC and device paths, and Windows' shells and script hosts by name.
- **Starting has calls of its own** on the `Processes` port, `check` and `begin`, in place of a variant of `Program`. Checking a signature takes some 75 ms, and `start` may not block. One call, `news`, tells of every process that started, was refused or ended, and says whether it is an extension's or a native app's.
- **Our own job objects** in `qordia-sys-windows`, not `process-wrap`: it needs a second `windows` crate, lets programs inherit the desk's handles, and cannot let a program start one outside the job.
- **`windows.open` resolves with a `StartedApp`** for a native app, `{ instanceId, appId, title, native: true }`, as the desk does not know its window before NA3.
- **`instances: "one"` holds for one run of the desk.** NA3 finds the window of a copy that runs from before.
- **`qordia doctor` asks the runtime** whether each program can start on this computer. `qordia validate` checks the entry and no more, as the computer that runs CI rarely has the program.
- **A revoked certificate is refused if Windows knows of it already.** A start never waits for the network.

### Tasks

- [x] Schema, codegen, manifest checks with a path and a fix for each problem, and a fuzz target for the argument parser.
- [x] `AppSource::Native`. `AppSource::has_windows()` answers several questions at once today (is it launchable, does it need the bridge, does the page get an origin). Split it by what each caller asks, so none treats a native app as a web app.
- [x] `qordia-policy` decisions, the ADMX, macOS profile and sample from codegen.
- [x] Authenticode check in `qordia-sys-windows`. Hold the file open against writes from the check until it has started, so it cannot be swapped in between.
- [x] The changes to `Processes` and `Launcher` above, and their fakes.
- [x] `windows.apps()`, the dock and the launcher list native apps, each with whether it can start here and why not.
- [x] CLI: `qordia add app <name> --native <path>`. `qordia validate` checks the entry, and `qordia doctor` says if the program is missing or policy refuses it.
- [x] `tools/native`: a small test program built from the repo, and `pnpm test:native`, which starts it on the real runtime.
- [x] An ADR, docs (`manifest.md`, `policy.md`, `it.md`, a new `native-apps.md`) and the site.

### Acceptance

- [x] A desk from a file starts the test program from the dock with its arguments, exactly as listed, including spaces, quotes and non-ASCII.
- [x] A desk from a URL starts nothing without `AllowedNativeApps`, and starts a listed program with it once policy trusts the desk.
- [x] A program with a changed byte fails a `publisher:` rule.
- [x] A `.cmd`, a path that leaves the desk's folder through a link, and a bare name found only in `HKCU` or on the PATH are each refused.
- [x] Quitting the desk leaves the program running with unsaved work intact, unless `closeWithDesk`.
- [x] A program whose launcher exits still counts as running until its real process ends.
- [x] With `BridgeEnabled` off, native apps still start and extensions still do not.
- [x] A page cannot pass a path or an argument by any call (test the platform API and FDC3).

### Prompt

```
Do milestone NA1 from docs/NATIVE_APPS_PLAN.md (start native apps, safely). First, without changing code, show me:
1) the manifest schema for type "native" and the native section, checked against the vendored AppD 3.0 types;
2) the policy keys and the decision table for desks from files and from URLs;
3) the changes to the Processes port and Launcher, and how one place routes each ended process to extensions or native apps;
4) every use of AppSource::has_windows() and what each caller really asks;
5) the job object approach, with process-wrap compared with our own code in qordia-sys-windows;
6) a draft ADR with the next free number, including the threat model: a hostile manifest, a hostile page, a swapped file.
Wait for my OK. Reuse the existing launcher; do not add a second one. Nothing goes through a shell.
```

---

## NA2: Intents, contexts and FDC3 for native apps (needs NA1)

**Goal:** raising an intent or calling `fdc3.open` starts a native app and gives it the context, whether or not it speaks FDC3.

### Design

**Connected apps (level 2).** `"native": { "fdc3": true }` says the program joins over the bridge.
- The desk starts it with `QORDIA_BRIDGE_URL` and `QORDIA_BRIDGE_SECRET`, as it starts extensions.
- An extension's secret works once. A native app's works for as long as its process runs, and joining again with it resumes the same instance and replaces the old connection. This is what the draft WSCP handshake asks for. Channels and listeners do not survive a drop, so the client puts them back, as `@qordia/node` does.
- A user may also start the program from the Start menu. So the app is in the bridge file too, as `other` apps are, and `connect({ appId })` works both ways.
- `fdc3.open` and intents wait for it to join and to listen, with today's timeouts: 30 seconds, then `ApiTimeout` or `AppTimeout`.
- `findIntent` lists it from its manifest entry before it runs, as it lists a web app.

**Started apps (level 1).** The program knows nothing of FDC3, but the manifest can say how to hand it a context:

```json
{
  "appId": "charts-classic",
  "title": "Classic Charts",
  "type": "native",
  "details": { "path": "C:\\Tools\\Charts\\charts.exe" },
  "interop": { "intents": { "listensFor": { "ViewChart": { "contexts": ["fdc3.instrument"] } } } },
  "native": { "contexts": { "fdc3.instrument": ["/symbol", "{id.ticker}"] } }
}
```

Raising `ViewChart` with AAPL starts `charts.exe /symbol AAPL`. The desk stands in for the program on the FDC3 side, so the raise succeeds once the program has started. The intent returns no result.

A context comes from another app, so it is untrusted input to a command line:
- One entry of the list is always one argument, whatever the value holds.
- Only strings and numbers fill a placeholder, at most 1 KiB, with no control characters.
- A value that would be the start of an argument may not begin with `-` or `/`, so a context cannot turn itself into an option.
- A missing or refused value fails the open or the raise with a clear reason, and the program does not start.

**A started app with no `contexts`** cannot tell anyone it is ready. FDC3 3.0 says `fdc3.open` launches it and then rejects with `ApiTimeout`. Follow the standard, and document that `windows.open` is the call that succeeds for these apps. Check in the design step whether the rejection may come at once instead of after 30 seconds.

**With `instances: "one"`** and the program already running: a connected app gets the context over the bridge. A started app cannot, so its raise fails with a reason, unless the program itself passes arguments to its running copy and the manifest leaves `instances` at `many`.

**Agents.** `open_app` and `raise_intent` may now reach native apps, always as a change the user approves each time. A standing grant does not cover them, and the approval names the program and shows the arguments made from the context.

### Approved design

Approved 1 Jan 2027. ADR 0032 has the reasons. Where this differs from "Design" above, this wins.

**A connected app's secret**
- Each start gets a new one, and the desk keeps only its hash, with the app and the instance. The program also gets `QORDIA_APP_ID`. The desk first takes all three variables out of what it inherited itself, for every native app.
- It works while a process of the program's job runs, which the desk asks Windows as the program joins, and only for the user it was started for. Joining does not use it up.
- A drop is `PageLost`: the instance leaves `findInstances`, what waits on it fails at once, and its user channel is kept. Joining again is `PageLost`, if the desk has not noticed the drop, and then `Connected`. The program's end is `Disconnected`.
- What comes from a connection counts only while it is the instance's own, so that an old one cannot touch the one that took its place. The old one closes with 4409, and its client does not join again.
- The app is in the bridge file too. A program that joins with that secret is a new instance each time. Any program of the user can read the file, so the secret of a start tells which instance a program is and protects nothing more.
- `@qordia/node` uses the environment if `QORDIA_APP_ID` is the app it wants and that desk still runs, and else the bridge files, so it finds the desk again after a restart.

**Placeholders**
- An entry is text with `{name.name}`, and `{{` or `}}` for a brace. Names are keys of objects: no index, default or expression. Filling is one pass.
- A value is a string that is not empty or a number, at most 1 KiB, with no control character and no `"`. Nor may it have one of the characters that Windows turns into `"`, `\`, `-`, `/`, `@` or a control character for programs that read their arguments in an ANSI code page, as those split the line after that. A test compares the list with Windows.
- Where nothing but white space comes before the placeholder, the value may not begin with `-`, `/` or `@`. Many programs read `@file` as more arguments.
- An argument with a space or a character outside ASCII is written in quotes. The limits of `details.arguments` hold for all arguments together, once filled.
- A refused value is named in the log and the audit by its entry and the rule, never by what it was.
- Errors in the manifest: `fdc3` with `contexts`, a context type that an intent lists and `contexts` lacks, intents with neither key, `resultType` or `listensFor` for channels on an app that is not connected, and an intent marked `read` for agents on any native app.

**What FDC3 answers**
- A connected app answers as a web app does. A started one with a context that `contexts` lists answers `open` and raises once its program has started, and a raise has an empty result. FDC3 3.0's text has `open` reject for every program that does not speak FDC3; here the desk hands the context over for it.
- A started app opened without a context it can take is started, and `open` rejects with `ApiTimeout` after 30 seconds, as FDC3 has the rejection come after the agent's timeout.
- What could not start, or has a refused value, is `ErrorOnLaunch` or `IntentDeliveryFailed` at once.
- The stand-in is one input to the agent, which says that an instance was given what it was launched with. The instance never connects, so nothing later is raised at it.
- `instances: "one"`: a connected app that runs, or that FDC3 is starting, gets the context. A started one that runs fails at once, and so does a connected one that has not joined since `windows.open` started it, or that another user left running.
- The resolver leaves out a new instance of an app that cannot start on this computer.

**Agents**
- The user approves everything that an agent asks of a native app, each time, also where it runs already. There is no "Allow until sign-out" for it, and no standing grant covers it. What an agent shares on a channel may reach a connected app, by the rules for sharing, and starts none.
- The approval has the program's path from the manifest and a row for each argument that the context adds. The arguments are filled before anyone is asked: a refused value, or one that the window cannot show whole, goes back to the agent. An agent that raised through FDC3 itself gets `ResolverUnavailable`, which has no room for the reason. The reason is in what `call_tool` answers, and in the log.
- `open_app` answers once the program runs for an app without `fdc3`, if it gives no context. With a context of a type that the app does not take, it is refused before anyone is asked.

**The dock** lists connected programs, also those of `type` `other`, through `channels.programs()` and an event, and puts them on channels, under its settings for windows and channels.

### Tasks

- [ ] `native.fdc3` and `native.contexts` in the schema, with checks: a context the app lists but cannot take is an error. Placeholder filling is a pure function with property tests and a fuzz target.
- [ ] Secrets that last as long as the process, and joining again as the same instance.
- [ ] Launch for `open`, `raiseIntent` and `raiseIntentForContext` in `qordia-fdc3`, which stays pure: it sees only a launchable app.
- [ ] The desk's stand-in for started apps.
- [ ] `qordia-agents`: place native apps in the grant and the approval.
- [ ] The resolver lists native apps, new and running. The dock can put a connected one on a user channel, which closes the gap M7 left for programs.
- [ ] Extend `pnpm test:native` with a connected and a started program, and run the conformance suite again.
- [ ] Docs: `native-apps.md`, `bridge.md`, `fdc3.md`, and `examples/native-desk.json`.

### Acceptance

- [ ] From the example blotter, `ViewChart` starts the connected test program, which receives the instrument with its metadata and returns a result.
- [ ] The same raise starts the unconnected one with `/symbol AAPL`.
- [ ] Tickers such as `/admin`, `" & calc`, one of 2 KiB and one with a newline never change the number or the meaning of arguments (property test).
- [ ] A connected program that drops its connection rejoins as the same instance.
- [ ] A second program that presents a secret after its process ended is refused.
- [ ] An agent cannot start a native app without approval, even with a standing grant.
- [ ] FDC3 3.0 conformance still passes over Tauri IPC and over the bridge.

### Prompt

```
Do milestone NA2 from docs/NATIVE_APPS_PLAN.md (intents, contexts and FDC3 for native apps). First, without changing code, show me:
1) the life of a secret for a native app, and how rejoining as the same instance changes qordia-adapter-bridge and the runtime;
2) the placeholder grammar for native.contexts and every rule that stops a context from injecting arguments;
3) what fdc3.open and raiseIntent answer for a connected app, a started app with contexts and one without, checked against the FDC3 3.0 spec;
4) how agents' approvals show a native app.
Wait for my OK. Keep qordia-fdc3 pure, and add no new kind of message to the bridge.
```

---

## NA3: Native windows in the dock and layouts (needs NA1; saved app state needs NA2)

**Goal:** a saved layout brings native windows back where they were, and the dock treats them like the desk's own.

### Design

- **A port of its own.** `WindowHost` is about webviews (`reload`, `rebuild`, `dress`), which means nothing here. Add a small `NativeWindows` port in `qordia-windows`: list, place, focus, ask to close, and report changes. The `WindowRegistry` holds both kinds, so snapping, monitor clamping and `windows.list()` are reused.
- **An adapter crate, `qordia-adapter-native`,** for `NativeWindows`. `winsafe` already has safe calls to list, place and focus windows. Hearing changes (`SetWinEventHook`) and asking a window to close (`PostMessage` with `WM_CLOSE`, which `winsafe` marks unsafe) go in `qordia-sys-windows`.
- **Finding the window.** The first visible, unowned, top-level window of a process in the app's job. Where a program shows a splash first, `native.windowTitle` gives a pattern (a prefix or `*`, not a regular expression). For Excel-style handover, the desk may look for a matching window of the same program file outside the job, only with `windowTitle` set.
- **One main window for each instance.** The program's dialogs and other windows are left alone.
- **Layouts.** `SavedWindow` already has the app, monitor and bounds. Add whether it was maximised or minimised, which it lacks, through the existing migrations. On restore, a running instance is moved, and otherwise the app is started and its window placed when it appears, within 30 seconds. A program that never shows a window does not hold up the rest of the layout.
- **Arguments are never saved,** since they may hold a context. A connected app saves its state as web apps do: `onSaveState` and `getSavedState` become bridge calls, with the same 64 KiB cap.
- **What it cannot do,** said in the docs: windows of programs run as administrator cannot be moved, and Windows decides when a window may take the keyboard. Capture, print and clipboard protection do not reach native windows. Channel dots and borders are not drawn on them; the dock shows their channel.

### Tasks

- [ ] The port with a fake, the adapter, and the two calls in `qordia-sys-windows`.
- [ ] Registry, layouts and migrations. Autosave counts native windows.
- [ ] Dock, launcher and `windows.*` for native windows, under the existing `windows.manage` permission.
- [ ] Locking the desk leaves native windows alone, as they are the user's own programs. Say so in `data-protection.md`.
- [ ] `pnpm test:native`: save, close and restore on two monitors with different scaling (by hand where CI has one).

### Acceptance

- [ ] Save a layout with two web apps and two native ones, close all, restore: all four are where they were, at 100% and at 150% scaling.
- [ ] A window whose monitor is gone comes back on screen.
- [ ] A native app that takes 20 seconds to start is placed when it appears, and one that never does leaves the rest of the layout intact.
- [ ] Closing it from the dock lets the program ask to save, and Cancel keeps it running.
- [ ] A window of an elevated program gives a typed error, not a hang.
- [ ] A burst of window events stays within its bounded queue.

### Prompt

```
Do milestone NA3 from docs/NATIVE_APPS_PLAN.md (native windows in the dock and layouts). First, without changing code, show me the NativeWindows port, how the registry holds both kinds of window, how a window is matched to an instance, the layout schema change with its migration, and a small spike of SetWinEventHook with its queue and thread. Test the spike with Notepad, Excel and a WPF app if they are on this computer. Wait for my OK. Reuse the geometry and clamping of qordia-windows.
```

---

## NA4: The .NET client (needs NA2)

**Goal:** a WPF or WinForms developer adds one NuGet package and gets FDC3 in a few lines.

### Design

```csharp
await using var desk = await QordiaDesk.ConnectAsync();   // app id not needed when the desk started it

await desk.Fdc3.AddContextListener<Instrument>("fdc3.instrument", (instrument, metadata) => Show(instrument));
await desk.Fdc3.JoinUserChannel("fdc3.channel.1");
```

- **`Qordia.Client`** implements `IDesktopAgent` from FINOS's `Finos.Fdc3`, so code written for it runs on other FDC3 desktops that support it. The stable package is 2.1.0. A `3.0.0-beta.1` came out on 20 Nov 2026. Build on the 3.0 line, and publish ours as a pre-release until theirs is stable. The sample above is a sketch: take the exact names from that package.
- **Targets:** `netstandard2.0`, for programs still on .NET Framework 4.8, and the current .NET LTS.
- **Same behaviour as `@qordia/node`:** finds the desk by the environment or the bridge file, checks the desk's process still runs before it gives a secret, joins again with bounded waits and puts listeners back, and gives the same error codes.
- **Events on the right thread.** It captures the `SynchronizationContext`, so handlers may touch the UI.
- **Generated types.** The message types come from `schemas/ipc/` through codegen, never by hand.
- **No Rust and no native binary** in the package.
- State, tokens, and `OnSaveState` once NA3 is done.

### Tasks

- [ ] The package, its tests against a headless desk, and samples in WPF and WinForms.
- [ ] `templates/app-dotnet` and `qordia add app <name> --dotnet`. Move `templates/extension-dotnet` onto the client.
- [ ] The FDC3 conformance cases that `IDesktopAgent` can express, run over the bridge.
- [ ] NuGet publishing in the protected release job, with an SBOM and trusted publishing (*verify* the current options in the design step).
- [ ] Docs: a .NET page beside `node.md`.

### Acceptance

- [ ] On a clean Windows machine with the .NET SDK, the template joins a desk and follows the blotter within 5 minutes.
- [ ] The same source builds and runs on .NET Framework 4.8 and on the current LTS.
- [ ] After the desk restarts, a program the user started joins again with its listeners.
- [ ] Its error codes and those of `@qordia/node` match, checked by one shared test table.

### Prompt

```
Do milestone NA4 from docs/NATIVE_APPS_PLAN.md (the .NET client). First check the state of Finos.Fdc3 3.0 on NuGet and tell me what its IDesktopAgent lacks. Then show me the public API of Qordia.Client, its target frameworks and dependencies, the type generation, and the reconnect behaviour beside @qordia/node's. Wait for my OK. Generate message types from schemas/ipc; write none by hand.
```

---

## NA5: Adapters, with Excel as the first (after the pilot; needs NA2)

**Goal:** a program nobody can change takes full part in the desk, both ways, under its own name.

### Design

- **An adapter is an extension.** It is packaged, started and supervised by what M7 built. The app's entry names it: `"native": { "adapter": "acme.excel" }`.
- The adapter joins as the app, not as itself, so other apps, the resolver and the audit log see "Excel". It gets the app's permissions and no others. An adapter may serve only the apps that name it.
- The desk still starts the program and tracks its windows. The adapter only translates.
- **`@qordia/excel`,** the reference, is a .NET program on `Qordia.Client` that uses Excel's COM API: broadcast the instrument in the selected cell, put a received context in a named range, and handle `ViewInstrument`. The mapping is configuration, not code. It never runs macros, and writes only to ranges the configuration names.
- A desk from a URL has no extensions, so it has no adapters.

### Acceptance

- [ ] Selecting a ticker in Excel changes the example chart, and selecting a trade in the blotter fills a cell.
- [ ] Other apps see Excel as the source, and the audit log names both Excel and the adapter.
- [ ] A context whose value starts with `=`, `+`, `-` or `@` lands in the cell as text, not as a formula.
- [ ] Killing the adapter leaves Excel running, and it recovers within its retry budget.

### Prompt

```
Do milestone NA5 from docs/NATIVE_APPS_PLAN.md (adapters, with Excel first). First show me how an extension joins as the app it adapts, what stops it from joining as another, how the audit log names both, and the Excel configuration format. Compare COM with an Office add-in, and recommend one. Wait for my OK.
```

---

## NA6: Named pipe transport (only if needed)

Build this only when a real program cannot use the WebSocket: security software blocks loopback ports, or its platform has no WebSocket client.

It would be a second way into the same bridge: `\\.\pipe\qordia-<desk>-<user>`, open to the current user only, refusing remote clients, carrying the same JSON messages, each after a 4-byte length. The handshake, secrets, checks and limits are the bridge's, unchanged. If building it needs a second message format, stop.

---

## NA7: Services, direct calls between apps (optional; needs M7, and NA4 for its .NET part)

**Goal:** an app calls a function in another app and gets the answer, or follows its events, with types and a few lines of code. It fills the role of OpenFin's Channel API, for web pages, Node.js, native apps and extensions alike.

### When to use which

| You want to | Use |
|---|---|
| Share what the user is looking at, with any app that cares | FDC3 broadcast |
| Ask for something to be done, and let the user or desk pick the app | FDC3 intent |
| Call one app you know, for an answer | A service |
| Follow one app's own events, such as "order 42 filled" | A service |
| Keep a value that apps share and that outlives them | `state` |
| Stream market data or large files | Your own backend, not the desk |

FDC3 stays the default, because apps from other vendors speak it. Services are for apps that are written to work together. The docs say so first.

### What a developer writes

A contract that both apps import. It is only types:

```ts
export interface Pricing {
  methods: { quote(request: { ticker: string }): { price: number } };
  events: { moved: { ticker: string; price: number } };
}
```

The app that provides it:

```ts
import { services } from '@qordia/platform';

const pricing = await services.provide<Pricing>('acme.pricing', {
  quote: async ({ ticker }, { caller }) => ({ price: await priceOf(ticker) }),
});
await pricing.publish('moved', { ticker: 'AAPL', price: 191.2 });
```

The app that uses it:

```ts
const pricing = services.connect<Pricing>('acme.pricing');

const { price } = await pricing.call('quote', { ticker: 'AAPL' });
await pricing.subscribe('moved', ({ ticker, price }) => show(ticker, price));
```

And each says so in the manifest:

```json
{ "appId": "pricer",  "services": { "provides": ["acme.pricing"] } }
{ "appId": "blotter", "services": { "uses": ["acme.pricing"] } }
```

The names above are proposals; settle them in the design step. They avoid the word "channel", which already means an FDC3 channel and the `channels` part of `@qordia/platform`.

### What makes it easier than a channel API

- **No start order to get right.** `connect` returns at once. A call waits for the provider to appear, up to its timeout, then fails with `unavailable`.
- **No reconnect code.** Subscriptions come back when the provider or the desk restarts. A call that was under way fails, and is never sent twice, as it may have placed an order.
- **Types from end to end,** for method names, requests, answers and events.
- **Ordinary errors.** A handler that throws a `QordiaError` gives the caller the same `code`. Any other throw arrives as `internal`, without its stack.
- **The caller's identity comes from the desk.** `caller` has the app id and instance, which a page cannot forge, so a provider needs no handshake or shared password.
- **Timeouts and cancelling built in:** 10 seconds by default, and an `AbortSignal` that the handler hears of too.

### Design

- **No new transport and no new kind of message.** Qordia already has a second family of messages beside FDC3's: platform calls and events, over IPC for pages and as `qordiaCallRequest`, `qordiaCallResponse` and `qordiaEvent` on the bridge. Services are new commands and events in that family. FDC3's messages and `qordia-fdc3` do not change, and `window.fdc3` stays pure.
- **Commands, roughly:** provide, withdraw, call, answer, cancel, publish, subscribe and unsubscribe. **Events:** a call for the provider, a cancelled call, a published event, and a provider that came or went.
- **A small pure crate, `qordia-services`,** owns who provides what, who subscribes, and which calls wait for an answer. `qordia-runtime` does the rest, as it does for intent choices.
- **Closed unless listed.** An app provides or uses only the names in its entry. So no app can pose as `acme.pricing`, and a reader of the manifest sees who talks to whom. Modules and extensions list theirs in `qordia-module.json`, and the desk's manifest grants them, as it does their permissions.
- **One provider at a time** for a name. A second `provide` gets `conflict`. Once the first leaves, another may take over.
- **Agents may not use services** until someone places each command in `qordia-agents`. An app that wants to serve agents marks an intent for them.
- **Limits,** in `limits.rs`: 64 services on a desk, 256 calls waiting for one provider, 256 subscribers to one service, and messages of the size FDC3's may have. A program that reads too slowly is closed with 4429, as today. Settle in the design step what happens to a page that does.
- **Records.** The first use of a service by an app instance is recorded as `service.used`, with both apps and the service, never the method's data. A refusal is a `permission.denied`. Broadcast interceptors do not see service calls, and the docs say so.
- **Everywhere with one behaviour:** `@qordia/platform`, `@qordia/node`, `useService` in `@qordia/react`, the test desk of `@qordia/testing`, and `desk.Services` in the .NET client.

### Tasks

- [ ] Schemas and codegen for the manifest's and modules' `services`, the commands and the events.
- [ ] `qordia-services` with property tests: each call is answered once at most, and nothing is left waiting when either side goes.
- [ ] Commands in the runtime and on the bridge's list, with `qordia-agents` refusing them.
- [ ] The TypeScript API, `useService`, and the .NET part once NA4 is done.
- [ ] The inspector lists services with their provider, users and waiting calls, on a desk started with `--dev`.
- [ ] An example: the blotter asks a Node.js pricing program for a quote and follows its events.
- [ ] An ADR, a docs page that opens with "When to use which", `bridge.md`, `manifest.md`, `node.md` and the AI skills in `templates/skills`.

### Acceptance

- [ ] A page calls a page, a page calls a Node.js program, and a Node.js program calls a page, with the same contract file. With NA4, a WPF program does both.
- [ ] A wrong method name or request fails to compile in TypeScript.
- [ ] The user starts before the provider, and its first call succeeds once the provider is there.
- [ ] The provider restarts: subscriptions go on, a call under way fails with `unavailable`, and its handler ran at most once.
- [ ] An app that does not list a service can neither provide nor call it, and the refusal is recorded.
- [ ] An agent is refused, whichever API it tries.
- [ ] Every limit has a boundary test, and FDC3 conformance still passes on both transports.
- [ ] The time a call takes, page to page and over the bridge, is measured and written in the docs.

### Prompt

```
Do milestone NA7 from docs/NATIVE_APPS_PLAN.md (services, direct calls between apps). First, without changing code, show me:
1) the public TypeScript API as a .d.ts, with the blotter and pricing example written against it, and two alternatives you rejected;
2) the manifest and module schema, the commands and the events, all inside the existing platform call and event messages;
3) the qordia-services crate: its state, and what happens to waiting calls when the caller, the provider, the session or the desk goes;
4) how a slow page and a slow program are held back;
5) a draft ADR with the next free number, saying when to use FDC3 and when a service.
Wait for my OK. Do not change qordia-fdc3 or window.fdc3, and add no transport or new message type on the bridge.
```

---

## Not planned now, and what would change that

- **Putting native windows inside desk windows, as tabs or groups.** Re-parenting another program's window breaks its input, scaling and accessibility in ways we cannot fix. Snapping windows side by side can come with Part D's window management.
- **ClickOnce, Citrix and Store apps.** AppD has the types `onlineNative` and `citrix`. Add one when a customer has such an app.
- **Installing or updating native apps.** Leave it to Intune or SCCM. The desk says when a program is missing.
- **Environment variables in the manifest.** They tend to end up holding passwords. Add them when an app needs one.
- **Sending each new context to a program that is not connected,** by starting it again and again. That is an adapter's job.
- **Streams of bulk data over the desk.** Services carry requests and events. Market data and files should come straight from a backend.
- **Starting a provider when a service is first called.** Add it after NA1 if apps ask for it.
- **DDE.** An adapter can speak it if someone must.
- **A Java client.** FINOS has Java bindings under review; look again when they are released.

---

## CLAUDE.md addition

Paste this after "AI milestones":

```markdown
## Native app milestones
NA1 to NA7 in docs/NATIVE_APPS_PLAN.md let desks start native programs, and apps call each other directly. Each follows these rules; that file has them in full.
- A native app is an app entry of `type` `native`. It uses the same `Processes` port, bridge, FDC3 agent, permissions and audit as everything else. Never add a second launcher or, unless NA6 is approved, a second transport. The bridge carries FDC3's messages and Qordia's platform calls and events (`qordiaCallRequest`, `qordiaCallResponse`, `qordiaEvent`), and no third kind.
- Pages ask for an app id. Only the manifest names a program, and only machine policy lets a desk from the network start one.
- Start programs directly with a list of arguments, never through a shell, a script or a shortcut, and never elevated.
- A context put into arguments is untrusted input: one placeholder never makes more than one argument or an option.
- Ask windows to close; never end a native app's process unless its entry says `closeWithDesk`.
- Audit records name the program, never its arguments.
- FDC3 is the default between apps. Services (NA7) are for direct calls between apps written to work together. They are platform commands and events, never part of `window.fdc3`, and an app provides or uses only those its entry lists.
- Windows first. Desk authors never compile anything.
```

## Sources

Checked 28 Dec 2026.

- Qordia's code and docs at `7c4f5b8`: `docs/bridge.md`, ADRs 0010, 0018, 0019 and 0023, `crates/qordia-adapter-bridge/src/launcher.rs`, `crates/qordia-runtime/src/runtime/extensions.rs`: https://github.com/qordia/qordia
- FDC3 App Directory schema, with the types `web`, `native`, `citrix`, `onlineNative` and `other`: https://fdc3.finos.org/schemas/next/appd.schema.json
- FDC3 3.0 `open`, for programs that never join: https://fdc3.finos.org/docs/api/ref/DesktopAgent
- Draft WebSocket Connection Protocol (preview, not adopted): https://deploy-preview-1941.preview-fdc3.finos.org/docs/next/api/specs/webSocketConnectionProtocol, in FDC3 pull request 1941, which was still open in the copy we read: https://github.com/finos/FDC3/pull/1941
- `Finos.Fdc3` on NuGet: https://www.nuget.org/packages/Finos.Fdc3
- `process-wrap` 11.1.0, read from its source: https://crates.io/crates/process-wrap
- OpenFin's Channel API, for comparison with NA7: https://resources.here.io/docs/javascript/beta/classes/OpenFin.Channel.html
- How others do it, for comparison only: Here's launch call (https://cdn.openfin.co/docs/javascript/29.108.73.19/tutorial-System.launchExternalProcess.html) and native windows in snapshots (https://resources.here.io/docs/core/container/layouts/native-snapshots/), and io.Connect's application configuration (https://docs.interop.io/desktop/developers/configuration/application/index.md)
