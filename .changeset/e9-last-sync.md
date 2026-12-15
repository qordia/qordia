---
'@qordia/cli': minor
'@qordia/protocol': minor
---

A desk with a state service syncs once more before it quits or signs the user out, for at most 3 seconds,
and when the user logs off from Windows, for at most 2. So what they changed last is there on their next
computer, and a desk with `state.local.mode` `memory` no longer loses it. The desk's windows are also
saved at log-off.
