---
'@qordia/cli': minor
'@qordia/protocol': minor
---

On Windows, the runtime starts again by itself after it crashes or stops responding for a minute, at
most three times in 10 minutes, with its windows as it last saved them. The user is told, and the audit
event `runtime.restarted` records it. A desk started with `--dev` does not. See `docs/resilience.md`.
