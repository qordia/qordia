# Virtual desktops

How to run desks on Citrix, Azure Virtual Desktop and other virtual desktops: what to keep when a user
logs off, what to leave out, and how to run without a GPU.

This page follows Microsoft's and Citrix's own guidance for WebView2 and Edge, and what the runtime
writes on Windows 11. **Qordia has not yet been run on Citrix or Azure Virtual Desktop.** Try it on one
host with a few users first.

## What the runtime writes

Its folders are in the user's `%LOCALAPPDATA%`. Windows Credential Manager keeps the runtime's secrets in
`AppData\Local\Microsoft\Credentials`, encrypted with keys in `AppData\Roaming\Microsoft\Protect`, and
the runtime registers `qordia://` links in the registry at each start. Nothing is on a share.

| Where | What | If it is lost |
|---|---|---|
| `app.qordia.desktop.<desk>\state.db*` | The last layout, workspaces, settings and app state, [encrypted](data-protection.md#the-desks-file-is-encrypted) | The desk opens as for a new user. A [state service](state-service.md) gives back all but the last layout, sensitive state and users' values of `machine` settings |
| `app.qordia.desktop.<desk>\modules` | The [pinned](manifest.md#modules) modules, themes and string packages, unpacked | The desk fetches them again at its next start |
| `app.qordia.desktop.<desk>\EBWebView` | WebView2's user data folder: in `Default`, and in a `WV2Profile_` folder for each app, module and [`session`](manifest.md#apps), what their pages keep, such as cookies and IndexedDB, and WebView2's caches | Users sign in to the apps again, and an app loses what it kept only in its page |
| `app.qordia.desktop\manifests` | Copies of signed manifests | A desk [needs its server](resilience.md#when-the-desks-server-is-down) at the next start |
| `app.qordia.desktop\audit`, `logs`, `crashes` | [Audit records, logs and crash dumps](telemetry.md) | They are gone, so send audit records elsewhere with `AuditSinks` |
| `app.qordia.desktop\installation` | The id of this installation | The [heartbeats](telemetry.md) count another installation |
| Windows Credential Manager | The refresh token, the key of `state.db`, and tokens for `AuditSinks` and `TelemetryEndpoint` | The user signs in again, `state.db` is set aside as `state.damaged`, and a destination that wants a token gets none |
| `HKEY_CURRENT_USER\Software\Classes\qordia` | The `qordia://` link, which opens a desk from a web page, unless Qordia's MSI for every user is installed: it registers the link under `HKEY_LOCAL_MACHINE` | Such links do nothing until the runtime has run once in the session |

A desk's folder is named for its `platform.id`, and for its origin too when its manifest comes from a
URL. Look in `%LOCALAPPDATA%` after its first start.

## Where the WebView2 folder should live

Leave it where it is, on a local disk, or in a profile container that Windows mounts as one, such as
FSLogix. Do not redirect `%LOCALAPPDATA%` to a share: WebView2's databases need a local disk. The
runtime has no setting to move the folder.

Two sessions of one user at once have not been tried, and FSLogix lets only one of them write to the
container. Give each user one session.

## Profiles that are kept

**FSLogix profile container.** Everything above is in the container, so there is nothing to set up. To
save space, leave out the caches below in `redirections.xml`, in the folder that `RedirXMLSourceFolder`
names, each path in full:
`<Exclude Copy="0">AppData\Local\app.qordia.desktop.acme-trading\EBWebView\ShaderCache</Exclude>`.

**Citrix Profile Management.** It keeps everything above unless you exclude `AppData\Local`. If you do,
include `AppData\Local\app.qordia.desktop*` and `AppData\Local\Microsoft\Credentials` again, or each
logon loses the key of `state.db`. Leave out the caches below.

These are safe to leave out, under `app.qordia.desktop.<desk>\EBWebView`:

- `BrowserMetrics`, `component_crx_cache`, `Crashpad`, `GPUPersistentCache`, `ShaderCache`,
  `Speech Recognition` and `Subresource Filter`
- In `Default` and in each `WV2Profile_` folder: `Cache`, `Code Cache`, `DawnGraphiteCache`,
  `DawnWebGPUCache` and `GPUCache`

Keep the rest of those folders as a whole: their `IndexedDB`, `Local Storage`, `Network` and
`Service Worker` hold what the apps' pages keep. A `WV2Profile_` folder is named by 32 hexadecimal
digits made from its app's or module's id, or its session's, so it has the same name on every computer.

## Profiles that are not kept

Where each logon starts with an empty profile, set up the desk so that what matters is not only there:

- A [state service](state-service.md) or a [storage server](storage-server.md), for workspaces, settings
  and app state. The desk syncs once more when the user
  [quits, signs out or logs off](manifest.md#layouts-and-state), for at most 2 seconds at log-off.
  Sensitive state and users' values of `machine` settings never leave the computer, so they are lost.
- `state.defaults.workspace` in the [manifest](manifest.md#layouts-and-state), so that a user starts with
  the team's workspace. The last layout stays on the computer, so it is lost. Users who want theirs
  save it as a workspace and make it their default.
- `AuditSinks` in [machine policy](policy.md), so that audit records leave the computer. A destination
  that wants a token needs it put back at each logon.
- The [pinned](manifest.md#modules) modules and themes near the hosts, as each logon fetches them again.

Leave `state.local.mode` at `cache`: its files last the session, which is all such a profile allows.
With `memory`, apps would also forget their sign-ins whenever their last window closes.

Users sign in to the desk at each logon, as the refresh token is gone too. With Microsoft Entra ID and
`WebViewSingleSignOn` set in [policy](policy.md), the apps' pages may sign in without typing. The
[admin service](admin-service.md) counts each logon as another installation.

## Without a GPU

WebView2 draws in software when a host has no GPU, with no setting. Do not pass `--disable-gpu`: the
fallback is already chosen, and the switch also turns off what still works. Animation costs processor
time, so turn off "Animation effects" in Windows, which the runtime's own pages and modules follow.

## The WebView2 runtime in an image

Install the Evergreen WebView2 runtime for all users in the golden image. A host that goes back to its
image when it restarts loses what WebView2 updated meanwhile, so update the image itself, often, as
WebView2's security fixes come with it.

## Hosts with many users

Each user has their own desk and their own WebView2 processes. On a pilot host, set `TelemetryMode` to
`metrics`, read what they use from
[`qordia.process.memory` and `qordia.app.memory`](telemetry.md#the-heartbeat-and-metrics), and plan the
hosts by that.
