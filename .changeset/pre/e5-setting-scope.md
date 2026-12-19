---
'@qordia/protocol': minor
'@qordia/module': minor
'@qordia/dock': minor
---

A module's setting may declare `"scope": "machine"`, so a user's value of it stays on the computer
they set it on rather than following them to their others. The dock's `position` and `reserve`
are such settings now, as each computer's screens may differ; a value a user gave them before
stays behind with their other settings, so the dock takes the desk's until they set it again.
