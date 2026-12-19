---
'@qordia/cli': minor
---

The runtime's own copy of a Qordia module now comes before a package of the same name in a
`node_modules` folder above the desk, which another user of the computer may have put there. A desk
started with `--dev` takes the one in `node_modules` first, as before.
