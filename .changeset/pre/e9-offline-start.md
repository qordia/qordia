---
'@qordia/cli': minor
'@qordia/protocol': minor
---

A signed desk opens while its server is down. The runtime keeps the last manifest of each desk whose
signature machine policy checks, and opens the desk from it, checked again, when the server cannot be
reached or answers with an error of its own. The user is told, and the audit event `manifest.loaded`
says when the server last gave the manifest. `OfflineGraceMinutes` now also limits how old that may be,
and `0` turns it off. A team file that the manifest pins opens from a copy too. See `docs/resilience.md`.
