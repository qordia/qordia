# Install Qordia on your computers

There are two ways to put desks on your users' computers:

- **The shared runtime.** Qordia's MSI installs the Qordia launcher and a version of the runtime. The
  launcher opens any desk from a `qordia://` link or a manifest's URL, on the version of the runtime
  the desk pins in [`runtime.version`](manifest.md), or else on the newest one installed. Several
  versions stay side by side, and [machine policy](policy.md) says which are fetched. Use it when
  your company runs several desks, or wants to choose when each moves to a new runtime.
- **A desk's own installer.** [`qordia package --installer`](cli.md#an-installer) writes an
  installer of one desk with the runtime it names, in the desk's name and with its icon. Use it to
  ship one desk, to people outside your company too.

The rest of this page is about the shared runtime, on Windows. On macOS, until Qordia has a PKG,
install a desk's own installer, or let the [CLI](cli.md) fetch the runtime.

## The MSIs

Each [release](https://github.com/qordia/qordia/releases) has four MSIs:

| File | For | Installs to |
|---|---|---|
| `qordia-<version>-x64.msi` | Every user of an x64 computer | `C:\Program Files\Qordia` |
| `qordia-<version>-arm64.msi` | Every user of an Arm computer | `C:\Program Files\Qordia` |
| `qordia-<version>-x64-user.msi` | The user who installs it, with no administrator | `%LOCALAPPDATA%\Programs\Qordia` |
| `qordia-<version>-arm64-user.msi` | The same, on an Arm computer | `%LOCALAPPDATA%\Programs\Qordia` |

Give each computer the MSIs of its own architecture only. Windows on Arm installs an x64 MSI too,
into the same folder, and removing one would then break the other.

Each installs `qordia-launcher.exe` and the runtime in `runtimes\<version>`, and registers
`qordia://` links for the launcher, under `HKEY_LOCAL_MACHINE` for every user and under
`HKEY_CURRENT_USER` for one. It adds no Start menu entry: users open desks from links.

The MSIs are not signed with Authenticode yet, so SmartScreen warns a user who downloads one in a
browser. One that you deploy with Intune, Configuration Manager or Group Policy is not warned of:
[deploy with your tools](deploy-tools.md) says how.
Check a download against `SHA256SUMS` on the release, or [check its
attestations](security/releases.md#checking-a-download), which say how it was built and what it
holds. The launcher checks each runtime against the release's signed statement before it runs it.

## Install silently

```powershell
msiexec /i qordia-0.1.0-x64.msi /qn /l*v install.log
```

`/qn` shows nothing, and `/l*v` writes a log to read if it fails. Two properties set the computer up
as it installs:

| Property | What it does |
|---|---|
| `POLICYFILE` | The full path of a [policy file](policy.md), such as `POLICYFILE="C:\Deploy\qordia-policy.json"`. Its settings replace the machine policy in `HKEY_LOCAL_MACHINE\Software\Policies\Qordia`, where the Group Policy templates write. A file that policy finds a problem in fails the install, and the machine policy stays as it was. For every user only. |
| `WEBVIEW2FOLDER` | The folder of a [Fixed Version](https://learn.microsoft.com/microsoft-edge/webview2/concepts/distribution) of WebView2 for the runtime, such as `WEBVIEW2FOLDER="C:\Program Files\WebView2\131.0.2903.70"`. It sets Microsoft's `BrowserExecutableFolder` policy for `qordia-shell.exe`, which stays when Qordia is removed, so that you can change it. For every user only. |

The launcher reports a problem with the policy file in the install's log. To check a file first, run
`npx @qordia/cli validate --policy qordia-policy.json`.

## Versions side by side

Install the MSI of each version you want. Installing one never removes another, and the launcher of
the newest stays until you remove the last version:

```powershell
msiexec /i qordia-0.2.0-x64.msi /qn
msiexec /x qordia-0.1.0-x64.msi /qn
```

A desk that pins a version you have not installed opens on it once the launcher fetches it, if
`UpdateMode` allows, and otherwise on the newest version installed.

## Updates

[`UpdateMode`](policy.md) says what the launcher and the runtime fetch for the user, beside what you
install. Where Qordia is installed for every user, it is `managed` unless you set it: only the
versions desks pin are fetched, and you install the rest. With `self`, the runtime checks
`UpdateChannel` (`stable` or `beta`) for a newer version every 6 hours, and the next desk to open
uses it. Each version fetched is checked against its signed statement as the CLI checks it, and
`AllowedRuntimeVersions` limits which may run.

### Update rings

With `self`, [`UpdateRing`](policy.md) chooses when a computer takes a version:

- `pilot`, the default, takes each version as soon as it is on its channel. Give it to a few
  computers whose users tell you when something breaks.
- `broad` takes a version once it has been out for 7 days, unless Qordia held it back in that time.
  A version withdrawn is never offered again, and its computers leave it once the fix has been out
  for 7 days. If that is too long for you, take the fix yourself: set `pilot` for a while, or
  install its MSI.

The heartbeat names each installation's channel, and its ring where it updates itself, so the
[admin service](admin-service.md) shows how many run each version in each ring. With `managed`, rings do not apply: your own rings in
Intune or Configuration Manager decide when each group of computers gets a version's MSI.

### A mirror

Where computers may not reach GitHub, or you want to choose what they take yourself, set
[`UpdateMirrorUrl`](policy.md) in the computer's policy to a folder of your own, on a web server or
a file share. Lay it out as Qordia's own:

```text
v0.4.1/                       the files of GitHub's release v0.4.1, as they are
  qordia-runtime-0.4.1.json
  qordia-runtime-0.4.1.json.jws
  qordia-runtime-win32-x64-0.4.1.tgz
stable.json                   {"channel": "stable", "version": "0.4.1"}
stable-broad.json             {"channel": "stable", "version": "0.4.0"}
```

A desk's pinned versions and, with `self`, the updates come from there. You write the channel files,
so you decide when each ring moves. A version from the mirror is checked against its signed
statement as one from GitHub is, so a mirror cannot change what runs. The CLI takes a mirror from
`QORDIA_RUNTIME_MIRROR` instead.

## WebView2

The runtime shows a desk's windows with WebView2, which needs to be
[120.0.2210.55 or later](platforms.md#webview2). Leave it to update itself, as Microsoft
recommends: the Evergreen WebView2 Runtime comes with Windows 11, and Edge's updater keeps it
current, with its security fixes. These policies of Microsoft's change that:

- **A time without updates.** `UpdatesSuppressed`, in Microsoft Edge Update's own
  [policies](https://learn.microsoft.com/deployedge/microsoft-edge-update-policies), names a time
  of each day, up to 16 hours, when neither Edge nor WebView2 updates on the computer: such as the
  hours your users trade.
- **Roll WebView2 back.** `DowngradeVersion`, under "Loader Override Settings" in WebView2's
  [policies](https://learn.microsoft.com/deployedge/webview2-downgrade-runtime), gives one program
  an older WebView2 while a new one breaks it. Set the value `qordia-shell.exe`, the runtime's
  program, which every desk runs in, to the exact version to go back to, such as `151.0.2178.0`:
  up to four versions back. Edge's updater
  fetches it, which takes up to an hour, and desks use it once they start again. It works only
  with the Evergreen runtime, and is not a way to stay on a version: it ends by itself once that
  version is too old.
- **A version of your own.** The MSI's [`WEBVIEW2FOLDER`](#install-silently) gives the runtime a
  Fixed Version of WebView2. Nothing updates it, so you must install each of Microsoft's security
  fixes yourself, and keep it at the runtime's minimum or later.

## Roll back

If a new version misbehaves, the user's desks with no pin can go back to the version before it:

```powershell
& "C:\Program Files\Qordia\qordia-launcher.exe" --rollback 2> rollback.txt
```

It says what it did on its error output, or in a dialog when it has none. It marks the newest
version as bad for that user: no desk of theirs opens on it, even one that pins it, and no update
brings it back. The launcher does the same by itself when a version crashes before its desk is up.
To roll back for everyone, remove that version's MSI, or leave it out of `AllowedRuntimeVersions`.
