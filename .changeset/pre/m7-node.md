---
'@qordia/node': minor
'@qordia/sdk-fdc3': minor
---

`@qordia/node`, a Node.js program's place on a running desk: `connect({ appId })` finds the desk and
joins it as one of its apps of `type` `other`, and gives the program standard FDC3 3.0, the desk's
state and the user's tokens, with the platform SDK's `QordiaError`. It joins the desk again after a
drop, with its channels and listeners. See `docs/node.md`.

`QordiaMessaging.resubscribe()` subscribes the FDC3 proxy's listeners again over a new connection
to the desktop agent, and `EXCHANGE_TIMEOUT_MS` is how long a request waits for its answer.
