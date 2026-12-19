---
'@qordia/cli': patch
---

On Windows, the CLI runs npm from the path only, never an `npm.cmd` or `npm.exe` in the folder it
runs npm in, such as a theme folder `qordia theme validate` checks.
