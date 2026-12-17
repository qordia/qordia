---
'@qordia/cli': minor
---

The runtime opens a local bridge for each desk with apps of `type` `other`, so programs outside the
desk, such as Node.js services, join its FDC3 bus and call its state, tokens and intent resolver. It
listens on 127.0.0.1 only, and a program proves which app it is with a secret that the desk writes,
each time it starts, to a file only the user may read. Machine policy closes it with `BridgeEnabled`.
See `docs/bridge.md`.
