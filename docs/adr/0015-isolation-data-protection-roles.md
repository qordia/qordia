# 0015: Isolation, data protection and roles

- Status: accepted
- Date: 2026-12-13
- Milestone: E6
- Changes: ADR 0003 (each app has a browser profile of its own), ADR 0007 and ADR 0008 (team
  documents by role, and users who publish them), ADR 0011 (`DataProtection*` and
  `WebViewSingleSignOn`), ADR 0013 (the heartbeat names its installation), ADR 0014 (on Windows, an
  app with `theme.inject` `off` keeps the system's colour scheme)

## Context

A desk runs apps of many teams and vendors beside each other. A bank wants an app to see nothing
another keeps, the files a desk leaves on a computer to be unreadable without the user's logon, the
text of a sensitive app to stay out of screenshots, printers and other programs, and each user to
see the apps and layouts of their job. IT decides the second half by policy, not app by app.

## Decision

### Each app has a browser profile

On Windows, every window of a desk shares WebView2's user data folder, so one browser process serves
them, and each app has a named profile in it, with its own cookies, storage, cache, permissions and
colour scheme. Two windows on one address in two profiles read nothing of each other's (tried on
Windows 11 with WebView2 158). On macOS, each app has a `WKWebsiteDataStore` of its own, which needs
macOS 14, so that is the oldest macOS the runtime runs on (not yet tried). Linux has no profiles, and
its apps share one store.

Apps with the same `session` in the manifest share a profile. Each module has one of its own, and the
desk's own pages share one. A profile's id is the start of a SHA-256 of what kind of owner it has and
the owner's name, so a `session` named like an app is not that app's profile.

A WebView2 older than 101 has no profiles, and wry then puts every window in the same one without an
error, so the desk opens no window on one and says why in its log.

With `state.local.mode` `memory`, profiles are InPrivate. Pages of one profile share an InPrivate
session, which WebView2 forgets when the last of their windows closes, and it wrote none of their
cookies, storage or caches to disk (tried). So an app forgets its sign-in when its last window
closes, as it does when the user switches layouts, which closes every window first. wry gives each
private window on macOS and Linux a store of its own. `StateLocalMode` does not get the value `off`
that E2 planned: `memory` writes neither documents nor what pages store, and there is nothing left
for `off` to add.

Apart, apps no longer share the cookie of the company's sign-in page, so a user may sign in to each.
Apps of one vendor can share a `session`. IT can set `WebViewSingleSignOn`, which lets pages sign in
with the account the user is logged on to Windows with. It is off by default, as it is in WebView2,
and only the computer's policy sets it, because it grants.

### The local store is encrypted

The desk's SQLite file is encrypted whole by SQLCipher, with a random 256-bit key for each desk, kept
in the `SecretStore`: Credential Manager, which DPAPI protects, or the Keychain. A wrong key, or none,
reads as "not a database", and neither the file nor its write-ahead log holds any readable text
(tried). The runtime gets the key, and the SQLite adapter takes it as an argument.

| The key | The file | The desk |
|---|---|---|
| cannot be read | any | keeps its documents in memory until it quits, and leaves the file alone |
| is there | opens | uses it |
| is there | is not encrypted, from before E6 | encrypts it once, and deletes the plain one |
| is there or not | does not open | sets it aside as `.damaged`, and starts another |
| is not there | is not there | makes a key and a file |

SQLCipher refuses a connection once it meets a page that does not decrypt, so the desk checks every
page as it opens the file. On Linux the runtime has no keyring yet, so a desk there keeps its documents
in memory.

On macOS, SQLCipher uses Apple's CommonCrypto; elsewhere its build brings an OpenSSL. On Windows that
takes a quarter of an hour to build, which cargo repeats for each set of packages, so developers and CI
build it once with `tools/openssl.mjs`. The alternative, encrypting each record with
`aws-lc-rs`, adds no library, but would be a scheme of our own to defend in every security review,
and shows how many records there are and how long they are.

What pages store is in their profiles, which this does not encrypt. Disk encryption covers them, or
`memory`.

### What may leave a window is one decision

`qordia-permissions` decides a window's `Protection`: whether it may be captured, printed and
download, and who may read what it copies. It is the strictest of the app's `protection` in the
manifest and every level of policy (`DataProtectionCapture`, `DataProtectionClipboard`,
`DataProtectionPrint`, `DataProtectionDownload`), so a manifest only narrows. Policy holds for every
app and module. The decision travels in `WindowSpec`, and the window host carries it out or does not
open the window.

- **Capture.** On Windows, the window's display affinity is `WDA_EXCLUDEFROMCAPTURE`, set by the
  adapter, as tao ignores whether Windows took it. A capture of the window by another process is
  black (tried). Windows does not call it a security feature, and what WebView2 draws in windows of
  its own, such as the list of a `<select>`, is not covered. On macOS, the window's sharing type is
  `none`, but Apple says that no public API prevents capture, and since macOS 15 ScreenCaptureKit
  ignores it. The window opens all the same; the desk logs and audits that it is not protected, and
  IT can forbid screenshots with the restriction `allowScreenShot` of device management.
- **Clipboard.** `allow`, `desk` (only the desk's apps can paste it), `app` (only the app itself can)
  or `block`. It limits what leaves an app, never what comes in. With `desk` and `app`, the text goes
  to the runtime, and the system's clipboard gets a sentence that says so. Only the window with the
  keyboard gives the runtime a copy or gets one, so no app reads another's behind the user's back.
  Where the page does not paste itself, it gets the text alone: HTML from another app may hold scripts.
- **Print and downloads.** `block` turns off each way a user has: the page's `print()`, the keys, the
  context menu, the buttons of the PDF viewer, downloads and the save dialog of the File System Access
  API. Browser keys go together in WebView2, so find and reload go too.

This stops what users do, by mistake or not. It does not stop an app that means harm, which can send
what it shows to its own server; which apps run is the manifest's and policy's decision.

### Roles decide what a desk shows, and the services decide what they hand out

An app or a module may list `roles`, from `auth.roles.grants`; a user with any of them has it, and
without `roles` everyone does. The desk has one lookup of the apps its user may open, which the
launcher, FDC3, notifications and layouts all use. An app the user may not open answers as one the
desk does not have. The roles come from the ID token, at sign-in and again from each refresh that
returns one, checked for its issuer, audience, times and user. A refresh without an ID token, or with
one that fails a check, changes nothing. An ID token without the claim grants no role at sign-in, and
takes them all away when it answers the desk's own regular refresh, which asks for all of
`auth.scopes`. A refresh for an app's token asks for less, and a provider may send the claim only with
a scope left out there, so without the claim it changes nothing. A user who loses a role loses the
windows of its apps and modules.

A module with roles has no commands, keys, dock items, intents, interceptors or settings until its
user has one. It cannot fill the `sign-in` slot, which comes before any role. Where one module alone
may do something, such as resolve intents, modules for different roles may each be granted it: a user
with both has the first.

Anyone who can fetch the manifest can read it, before signing in. `roles` hides an app from a user;
it does not keep the app's existence secret, and the app's own server checks who uses it.

The storage services hold the team's documents for everyone in the place `team`, and those for one
role in `team.<role>`. A role's name is at most 64 characters, so places are no longer than a user's
and no provider's columns change. The Storage Protocol v1 gains, for the `team` scope, the query
`role`:

| Request | Without `role` | `role=*` | `role=<name>` |
|---|---|---|---|
| read, list | what the user sees: everyone's and those of each of their roles | everyone's alone | that role's alone, or 403 without the role |
| write, delete | everyone's, or 403 unless an admin | the same | that role's, or 403 unless an admin |

Where two of a user's places have the same key, a role's document wins over everyone's, and of two
roles the one whose name comes first in the alphabet. The same rule decides between the files in
`team.roles`. Admins read every role's place by name, though what they see without `role` is their
own. Services that do this say `teamRoles` in their capabilities; the conformance suite checks it
only there, and a service without it is still a v1 service, whose team documents are read-only.

A service takes the user's roles from the verified access token, with the grants in the desk's own
manifest (`QORDIA_DESKS`), so nobody keeps a second copy of them. A token without the claim, as Entra
ID sends for a user in more than 200 groups, grants no role.

`auth.roles.admins` names the roles that may publish. `workspaces.publish` and `unpublish` need the
permission `workspaces.publish`, and the service needs the role. The desk's copy of the team's
documents is each user's own, so that the next user of a computer does not see it.

### The admin service serves what IT signs

`services/admin-server` serves each desk's folder: the manifest, its signature and the files it pins.
Desks fetch them before anyone signs in, so they are public to whoever reaches the service. It checks
each signature against the public keys it is given and serves no desk whose signature is bad. It never
holds the key that signs. From the manifest it answers the FDC3 app directory, with the apps the
token's roles allow. Desks do not read that directory: their apps come from the signed manifest.

It takes the runtime's heartbeat as any OTLP collector does, with a token of its own for that
(`QORDIA_INGEST_TOKEN`), keeps the last of each installation in Postgres for 30 days, and counts them
for admins. The heartbeat gains a random id of the installation, and still names no user and no
computer. What this service shares with the state service, such as checking an access token, is in
`qordia-adapter-http`, which desks use too.

The plan has this service hold team layouts, settings and theme too. Layouts are the storage
service's, which syncs them already, over any provider; a second owner would need a second sync. The
team's settings and theme are files that the manifest pins, for everyone and by role, so that a desk
whose manifest must be signed takes no look or setting that is not.

### Smaller decisions

- One deployment serves one tenant: it trusts one issuer and has one database.
- The services keep when each user was last seen, once a day, as a document like any other.
  `qordia-storage-server prune` deletes the documents of users not seen for a time, and `erase` those
  of one user. Both work on the database of either service.
- The runtime's own copy of an `@qordia/*` package wins over one in a `node_modules` folder above the
  desk, where another user of the computer may have put it. With `--dev`, the installed one wins.
- `state.remote.kinds` sends a kind of document to a service of its own. `AllowedStateServices` covers
  each.
- Apps are not told the user's roles. Their own servers read them from the token.

## Consequences

- An app that keeps its sign-in in cookies asks for it once for each app or `session`, not once for
  the desk.
- A contributor's first build on Windows takes minutes longer and needs Perl; CI caches it.
- A protected window behaves differently on macOS, which the docs and the audit record say.
