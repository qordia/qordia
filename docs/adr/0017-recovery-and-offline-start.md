# 0017: Recovery and offline start

- Status: accepted
- Date: 2026-12-14
- Milestone: E9
- Changes: ADR 0007 and ADR 0008 (a desk syncs once more before it quits or signs out), ADR 0011 (a
  signed desk starts without its server, and `OfflineGraceMinutes` limits that too), ADR 0013 (the
  process that keeps crash dumps also starts the runtime again, and metrics for each app)

## Context

A desk runs all day. Pages crash or hang, WebView2's browser process ends, the runtime itself can
crash, and the server of the desk's manifest can be down when the user starts work. Before E9 each of
these left the user with a blank window, or with no desk.

What WebView2 158 does on Windows 11 was tried first, with a small Tauri app:

| What happens | What WebView2 reports |
|---|---|
| A page's process ends | It reports it at once. Loading the page again works. |
| A page hangs | Nothing while nobody uses the page. One report 16 seconds after a click, and none once the page answers again. |
| The browser process ends | One report for each window, at once. Their webviews answer nothing any more, and a window destroyed and built again under the same label works. |

## Decision

### Failed pages load again, a few times

The host reports a page that failed as `HostEvent::PageFailed`, with how: its process ended, it
hangs, or every webview's browser process ended. The runtime decides what follows:

| | An app's window | A module's window |
|---|---|---|
| its process ended | loads again | loads again |
| the browser process ended | is built again where it was | is built again |
| it hangs | asks the user whether to wait or load it again, as what they typed may be lost | loads again, as nobody types in it for long |
| it failed too often | shows a page that says so, with a link that loads the app again | stays down until the user signs out and in, or the desk starts again, and the user is told |

`Retries` in `qordia-core` is the budget: 3 in 10 minutes, after 1, 2 and 4 seconds. It is the same
for a page and for the runtime, and not a setting, as no desk is better off with another.

The failed page leaves the desktop agent at once, so no intent goes to it and what waits for it
fails. The window keeps its instance, and once its page is back, its user channel and the state its
app saved. The page that says an app stopped is the runtime's own, in the desk's theme, and has no
script. It does not suit modules, whose windows may be a strip 52 pixels wide or never take the
keyboard. It has a budget of its own, as the browser process may end while it shows.

A page loads again only while someone may use the desk, as any page does: behind a locked desk it
would get no token, and use up its tries.

A window that is built again never leaves the window registry: the host keeps back the report that
the old window closed, and reports `HostEvent::Rebuilt` or, if it could not, `Closed`. So apps that
watch windows do not see it go, the session that is saved meanwhile still has it, and a window that
was to close meanwhile closes then.

The sign-in page has no instance. The host tells the runtime that it failed, and the runtime opens
it again within a budget of its own. The splash and the About page just close.

On macOS, Tauri says when a page's process ends, and nothing says that a page hangs. On Linux nothing
says either.

### The runtime starts again after a crash, or when it is stuck

On Windows, a process of its own watches the runtime: the same binary, run again. It starts the
runtime again, with the arguments it had:

- after a crash, and
- when the event loop has not answered for 60 seconds, for which it ends the runtime first. It looks
  12 times, 5 seconds apart, so time asleep does not count.

Over a pipe, the runtime says that its event loop runs, and at last that the desk ends, so that a crash
on the way out does not bring it back. The same budget as for pages applies. The times of the last
starts pass from one to the next in the environment, as each runtime starts a watcher of its own. The
desk opens its last saved session, tells the user, and records `runtime.restarted`.

It is not the process that writes the crash dump (ADR 0013), which the crate we use for that ends with
the runtime. A desk started with `--dev` has no watcher: the CLI waits for the one it started.

Windows can start a program again by itself (`RegisterApplicationRestart`), but only for a crash that
reaches Windows Error Reporting, which the crash handler keeps from it, and only once it has run for
60 seconds.

### A signed desk starts without its server

The runtime keeps the manifest it loaded last from each address, with its signature, where it came
from after redirects, and when, in a file for each address, at most 32. Only a manifest whose
signature machine policy accepted is kept, as only that can be checked again. An older copy never
stays beside a newer manifest that is not kept. The address is kept without its user, password, query
and fragment, which may hold a token.

| The server | The kept copy |
|---|---|
| cannot be reached, as when either side refuses the other's certificate, does not answer in time, or answers 5xx | opens the desk, once today's policy accepts its signature and its address |
| answers 403, 404 or 410 | is deleted, so that a desk IT has withdrawn stays withdrawn |
| answers anything else, or with a manifest that is refused | is not used |

The files are not behind a port, as the copies of pinned modules are not: the runtime crate may read
and write files.

A proxy or a guest network that breaks TLS fails as a refused certificate does, so the two are not
told apart. A desk that opens offline waits 5 seconds, not 15, for what else it loads.

`OfflineGraceMinutes` now also limits how long ago the server last gave the manifest. At 0, no desk
starts offline, and no copy is kept. With none set, there is no limit.

Modules, themes, string packages and team files that the manifest pins by integrity open from the
copies ADR 0011 has the runtime keep. Others are left out, as when their server is down today. The
audit record `manifest.loaded` says when the copy was loaded from the server, and the user is told.

A user can write to their own folders, so they can put back an older manifest that IT signed, or
change when it was loaded, and open it while offline. Signatures have no date that would show it.
What it allows is still checked against today's policy, and at 0 nothing opens.

### One more sync

Before the desk quits, and before it signs the user out, it hides its windows and syncs once, for at
most 3 seconds. The thread that syncs does it, so two syncs never run at once. A desk started again
while it quits stays.

Signing out waits for the sync, as the provider's token goes with it, and the sync needs one. The
session that the desk keeps for the next start is deleted at once, so that the user does not come back
signed in if the computer stops meanwhile. `signOut()` resolves once the user is signed out.

When Windows ends the logon session, programs have 5 seconds in all, so the runtime saves its windows
with the state their pages gave last, rather than ask them, and syncs for at most 2.

## Consequences

- An app that fails at each start uses its budget in seconds, and then waits for the user.
- A page that hangs and that nobody uses is not noticed, as WebView2 does not say.
- The desk writes the manifest of each signed desk it opened to the disk, unencrypted. A manifest
  holds no secret.
- Signing out takes up to 4 seconds longer on a desk with a state service that does not answer.
