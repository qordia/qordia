# Data protection

What keeps the data of a desk's apps apart and its files unreadable, and how to check it. The reasons
are in [ADR 0015](adr/0015-isolation-data-protection-roles.md).

## Apps are apart

Each app has its own cookies, local storage, databases, caches and permissions, such as to use the
microphone. No other app of the desk can read them, even one that loads from the same address. The
windows of one app share them. Each module has its own too, and no desk reads another desk's.

Since the cookies of a sign-in page are each app's own too, a user may sign in to each app. Two
things help:
- Apps that belong together, such as those of one vendor, can share everything their pages store with
  the same `session` in the [manifest](manifest.md#apps):

  ```json
  { "appId": "acme-orders", "session": "acme" },
  { "appId": "acme-reports", "session": "acme" }
  ```

  Share a session only between apps that may read all of each other's data. They also share
  `prefers-color-scheme`, so their `theme.inject` must be the same.
- On Windows, IT can set `WebViewSingleSignOn` by [policy](policy.md#settings): pages then sign in to
  Microsoft Entra ID with the user's Windows account. Every page a desk shows can use it.

With `state.local.mode` [`memory`](manifest.md#layouts-and-state), set by the manifest or by policy,
nothing pages store reaches the disk, and an app forgets it when its last window closes. Switching
layouts closes every window first, so users sign in to their apps again after it. On macOS and Linux,
each window forgets on its own, and shares nothing even with another of its app. Whether
`WebViewSingleSignOn` works in this mode is not tried yet: Edge's own InPrivate windows do not use the
Windows account.

This needs version 101 of WebView2 or later, from 2022. On an older one the desk opens no window, and
its log says why. On macOS it needs macOS 14, the oldest the runtime runs on. Linux has no such
separation, and the apps of a desk there share their storage.

In this repository, `pnpm test:isolation` checks this on the real runtime, on Windows, with four apps
on one address.

## What leaves a window

An app's `protection` in the [manifest](manifest.md#apps) says what its user may not take out of its
windows:

```json
{ "appId": "acme-orders", "protection": { "capture": "block", "print": "block", "download": "block" } }
```

IT can block the same for every app and module of every desk by [policy](policy.md#settings), and what
either blocks is blocked.

| | With `block`, on Windows |
|---|---|
| `capture` | Screenshots, recordings and shared screens show the window black. |
| `print` | Pages cannot print. Ctrl+P, the browser's menu and the print button of its PDF viewer are gone. |
| `download` | Downloads are cancelled. Pages cannot save to a file of the user's, and users cannot drag text, links, images or files out. Ctrl+S, the browser's menu and the save buttons of its PDF viewer are gone. |

`clipboard` says where its user may paste what they copy in its windows:

| `clipboard` | |
|---|---|
| `allow`, the default | Anywhere. |
| `desk` | In the windows of the desk's apps and modules. |
| `app` | In the app's own windows. |
| `block` | Nowhere, as they cannot copy. |

It limits only what leaves the app: users can always paste into it. With `desk` and `app`, the desk
keeps the copy in its memory, at most 4 MiB, and the system's clipboard gets a notice in its place,
"What you copied in Acme Desk cannot be pasted here.", which is what other programs paste. A page whose
own code handles the paste gets the copy as HTML too, and in any type of its own; any other gets its
text.

- Nor can users drag text, links or images out, or use the browser's menu. What a page itself lets them
  drag, such as a card on a board, moves inside the app, but without text, HTML or links: give it a type
  of your own, such as `application/x-card`.
- Images cannot be copied.
- A frame of another site inside the app, and a page the app goes to on another site, cannot copy.
- An app where `clipboard` is `allow` can copy on what its user pasted into it from a `desk` app.
- Ctrl+C in the browser's PDF viewer is not stopped, so show no PDF in an app that must not leak text.

A window whose [tabs](windows.md#tabs) are several apps is black in screenshots while any of them has
`capture` `block`, also behind another tab. Each app keeps its own `print`, `download` and `clipboard`.

If Windows does not protect a window, it does not open, and the log says why. If it does not protect one
with tabs, the app stays in a window of its own. It needs version 2004 of
Windows 10 or later, and version 102 of WebView2.

On macOS and Linux, a window with `capture` `block` opens unprotected. The log says so, and the
[audit log](telemetry.md) has a `window.unprotected` record. On macOS, forbid screenshots with your
device management instead: `allowScreenShot` in Apple's restrictions payload. There the desk cancels
downloads, and stops what pages do themselves and the browser's menu, but this has not been tried on a
real computer yet.

Block `print` together with `download`, as a printer can make a file too, such as a PDF.

With `print` or `download` blocked, Windows takes away all the browser's own keys, so Ctrl+F, F5 and the
keys that zoom go too. Ctrl with the mouse wheel still zooms, and a page's own menus and keys still work.

This stops a user, not a camera pointed at the screen, nor an app that means harm: it can send what it
shows to its own server. Apps that share a `session` can read what each other's pages store, so they
must have the same `protection`.

In this repository, `pnpm test:protection` and `pnpm test:clipboard` check this on the real runtime, on
Windows.

## The desk's file is encrypted

A desk keeps its user's layouts and state, what its apps save through Qordia, and its copy of the
team's layouts in one file, `state.db`, in its folder of the user's local app data. SQLCipher encrypts
all of it, with a random key for each desk that the operating system holds for the user: Windows
Credential Manager or the macOS login keychain. Without the key, not even the names of the layouts can
be read.

| If | Then |
|---|---|
| the system does not give the key | the desk works, forgets its layouts and state when it quits, and leaves the file alone |
| the key is gone, or the file is damaged | the file is set aside as `state.damaged`, and the desk starts another; a [state service](state-service.md) gives it back what it had |
| the file is from before the runtime encrypted it | the desk encrypts it when it starts; a damaged one is set aside as it is, and can still be read |

The key protects the file from other users and from a copy, such as a backup or a stolen disk. It does
not protect it from a program that runs as the same user, which may ask the system for the key too.
The file does not hold what apps store in their pages, such as cookies and local storage: WebView2 keeps
those in the desk's folder, cookies encrypted and the rest not. Cover them with disk encryption, such as
BitLocker, or keep them off the disk with [`memory`](manifest.md#layouts-and-state). The same goes for
the [logs and audit files](telemetry.md).

On Linux, where the runtime has no keyring yet, a desk forgets its layouts and state when it quits.

In this repository, `pnpm test:state` checks this on the real runtime, on Windows.
