---
'@qordia/protocol': minor
'@qordia/platform': patch
---

An app in the platform manifest may be of `type` `other`: a program that runs outside the desk, such
as a Node.js service, and joins it over the local bridge. Its `details` is `{}`, and it gives none
of `window`, `session`, `protection` and `theme`. The desk never starts one: `open` and
`windows.open` refuse it, `windows.apps()` leaves it out, and other apps find it and raise its
intents only while it runs. `AppDetails` is now one type, whose `url` only a web app gives.

`Policy` has `BridgeEnabled`: when false, desks open no local bridge and start none of their
extensions (see `docs/policy.md`).
