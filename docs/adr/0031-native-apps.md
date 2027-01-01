# 0031: Native apps

- Status: accepted
- Date: 2026-12-31
- Milestone: NA1 (docs/NATIVE_APPS_PLAN.md)

## Context

Desks sit beside programs that will never be web pages: a WPF blotter, Excel, an in-house tool in C++.
Users want them in the same dock, and later in the same intents and layouts. Until now a desk could not
start one. An app of `type` `other` starts itself and joins over the bridge, and the only programs the desk
started were its extensions (ADR 0019).

Starting a program that a manifest names is running code on someone else's word. A manifest may come from
any URL, and any page of the desk may ask for an app.

## Decision

- **A native app is an app entry of `type` `native`,** FDC3's own type, with AppD's `path` and `arguments`
  and a `native` section for what AppD lacks. It has an app id, roles and audit records like any other app.
- **Pages ask for an app id.** Only the manifest names a program and its arguments, and no call takes
  either.
- **Policy decides what a desk from the network starts, and there is no prompt.** `AllowedNativeApps` lists
  programs by path, by folder or by who signed them. A desk from a file starts what its manifest lists
  unless that list is set. A desk from a URL, a link or a share starts only what the computer's list has,
  and only if policy also says which desks open. People click prompts through, and IT cannot audit that.
- **What is checked is what starts.** The runtime opens the program's file so that nobody can change, move
  or delete it, asks Windows for its real path, applies every rule to that path and that file, starts that
  path, and only then lets the file go.
- **No shell, no script, no elevation.** `CreateProcess` gets the path of an `.exe` and one line that Windows'
  own rules split back into the manifest's arguments. A program that needs an administrator fails and says so.
- **One launcher.** The `Processes` port gets calls for native apps beside those for extensions. Reading a
  signature takes a while, so `check` and `begin` answer later, through one call, `news`, which tells what
  became of every program and whose it is. The runtime hands each to its owner in one place.
- **Each start gets a job object of Windows,** as many programs start through a small one that exits at
  once. The app runs while any process of its job does. The job does not end its processes when the desk
  goes, and a program may start another outside it. The code is ours, in `qordia-sys-windows` (ADR 0010).
- **The user's work comes first.** The desk leaves native apps running when it ends. One with
  `closeWithDesk` has its windows asked to close as the user quits or signs out, and is ended if it still
  runs after ten seconds. Nothing is ended when the user logs off, which Windows asks each program about
  itself, nor when the desk crashes. The desk never starts one again by itself.
- **Records name the program, never its arguments.** `app.launched` and `app.closed` give its path, and
  `app.rejected` why one did not start.

## What this protects against

- **A hostile manifest.** From the network it starts nothing that the computer's policy does not list, and a
  listed program only for a desk that policy vouches for, because the manifest also gives the arguments: a
  browser or an interpreter that IT allows for one desk would run another desk's code. From a file it can
  start what its user could start by hand.
- **A hostile page.** It can open an app that the manifest lists, if its own entry has `apps.launch`. It can
  give it no path, argument, folder or variable. A desk runs at most 32 native apps.
- **A swapped file.** Nobody can write to the program between its check and its start, and a link that leads
  elsewhere is followed before the check. A program in the desk's folder has to be there once links are
  followed. Names such as `excel.exe` are looked up in the registry's list for the whole computer, not in
  the PATH, the current folder or the user's own list, all of which a user's other programs can write to.

## What it does not protect against

- **Files beside the program.** A DLL that a user can replace is loaded by a program that is itself intact.
  List programs in folders that users cannot write to.
- **A root certificate that the user added.** Windows then trusts what it signs, and `publisher:` with it.
- **Software that runs as the user.** It can start programs without the desk.
- **A desk run as an administrator.** What it starts runs as one too. Nothing needs that.
- **A program that runs what it is told.** The runtime refuses Windows' shells and script hosts by name, so
  that nobody lists one by mistake. Other programs also run a script or a command given as an argument, and
  a copy may have any name. Only policy decides which programs start.
- **A certificate that was revoked** and that Windows has not heard of. A start never waits for the network.

## Consequences

- The dock cannot say whether a native app is open, and `windows.list()` leaves it out, until the desk knows
  its windows (NA3). `windows.open()` resolves with a `StartedApp` in place of a window.
- `instances: "one"` finds the instance that this run of the desk started, and no other.
- A program that hands over to a copy that runs already, as Excel does, ends at once. To the desk the app
  opened and closed.
- `qordia validate` cannot tell whether a program is there, as the computer that builds a desk rarely has
  it. `qordia doctor` asks the runtime, which looks as it would before a start.
- Until NA2, agents opened no native app and the desk listed none to them. Now they may, and the user approves
  each use ([ADR 0032](0032-native-apps-and-fdc3.md)).
- On macOS and Linux native apps are listed as unavailable.

## What we did not choose

- **`process-wrap`** for the job objects. It needs a second crate of Windows' API, starts programs that
  inherit the desk's handles, and cannot let a program start one outside the job.
- **The plugin of Tauri that starts programs.** It takes the program from a page's call, within a scope that
  is fixed when the runtime is built.
- **Asking the user** before a program starts, as above.
- **A new setting that trusts a desk to start programs.** Policy says already which desks open.
