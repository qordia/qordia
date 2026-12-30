# When things fail

What the runtime does when a page, a module or WebView2 fails, what the user sees, and what is
recorded. The reasons are in [ADR 0017](adr/0017-recovery-and-offline-start.md).

## Pages that crash

A page whose process ends loads again by itself, in the window it was in: after 1 second the first
time, then 2, then 4. If WebView2's browser process ends, which takes every page of the desk with
it, each window is made again where it was. An app that was a [tab](windows.md#tabs) comes back as that
tab, and the others in its window go on. If the strip that shows the tabs goes on crashing, each app gets a
window of its own.

The app keeps its window, its user channel and the state it last
[saved](platform.md#workspaces). What its page only held in memory is gone, so save what users would
miss. Until it has loaded again, the app is closed for other apps: it gets no intents, and an app
that waits for its answer gets an error.

An app that fails a fourth time within 10 minutes is not loaded again by itself. Its window says so,
with a link that loads it. A module that does so stays down until the user signs out and in again, or
the desk starts again, and a system notification tells the user.

While the desk is locked, only its sign-in page loads again. The others do so once the user is back.

## Apps that hang

When an app does not answer a click or a key for about 16 seconds, the runtime asks the user whether
to wait or to load it again, as loading it loses what they typed. If they wait, it asks again after a
minute at the earliest. A module that hangs loads again without asking.

Only Windows says that a page hangs. On macOS the runtime hears only of pages whose process ended, and
on Linux of neither.

## When the runtime fails

On Windows, the runtime starts again by itself when it crashes, or when it has not responded for a
minute, for which it is ended first. The desk opens with its windows as it last
[saved](manifest.md#layouts-and-state) them, and a system notification tells the user.

Like a page, it has three tries within 10 minutes. After that, a message says so, and the desk stays
closed until the user starts it. It does not start again when someone ends it, as from Task Manager, or
when a developer started it with `--dev`. A crash while the desk still opens is not tried again.

## When the desk's server is down

The runtime keeps the last manifest of each [signed desk](policy.md#signed-desks) it opened from a
URL. When the server of the manifest cannot be reached, does not answer in time or answers with an
error of its own (500 to 599), the desk opens from that copy, and a system notification tells the user.

- Only a desk whose signature machine policy checks is kept. The copy is checked again each time, by
  the policy of that day. So a desk that `AllowedManifestUrls` lets open without its signature does not
  open without its server. To have every desk checked, set `RequireSignedManifest`.
- When the server answers 403, 404 or 410, the copy is deleted: withdraw a desk by deleting its
  manifest. After any other answer, the copy is not used. A server that refuses the user's client
  certificate gives no answer, so revoking the certificate does not withdraw the desk.
- `OfflineGraceMinutes` limits how long ago the server last gave the manifest. Set it to 0, and no desk
  opens without its server, and no copy is kept.
- Modules, themes, string packages and team files that the manifest
  [pins by `integrity`](manifest.md) open from copies too. Others come from their own servers, and are
  left out while those do not answer. So are apps: one shows what its page shows offline.

## What is recorded

Each failure is an [audit record](telemetry.md#audit-records): `page.failed` for a page, with the
app or module and what happened, and `runtime.restarted` for the runtime. When the browser process
ends, WebView2 may report both that and the end of a page's own process, and each is a record. The crash dump WebView2 writes for a page is
[kept, and sent only if policy says where](telemetry.md#crash-reports).

You can change what the user reads: the [desk's strings](manifest.md) from `stopped` to
`restartedWhy`.

In this repository, `pnpm test:resilience` crashes, kills and hangs the pages of the real runtime, on
Windows, checks that each comes back, opens a signed desk without its server, and crashes and hangs
the runtime.
