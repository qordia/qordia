---
'@qordia/protocol': minor
'@qordia/cli': minor
'@qordia/runtime-win32-x64': minor
'@qordia/runtime-win32-arm64': minor
'@qordia/runtime-darwin-universal': minor
'@qordia/runtime-linux-x64': minor
---

A window that was maximised comes back maximised with its workspace or session, and goes back from there
to the place it had before. It came back at its maximised size before, but not maximised.

Workspaces are saved as version 2 of their schema, `workspace.v2.json`. Those of version 1 still open. An
older runtime does not open those of version 2.
