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
