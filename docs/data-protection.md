# Data protection

What keeps the data of a desk's apps apart, and how to check it. The reasons are in
[ADR 0015](adr/0015-isolation-data-protection-roles.md).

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
