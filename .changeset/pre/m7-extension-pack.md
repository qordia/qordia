---
'@qordia/cli': minor
'@qordia/module': minor
'@qordia/protocol': minor
---

`qordia extension pack` writes the npm packages of an extension whose program is a binary: one for
each platform, which npm installs only on that platform, and the extension's own, which lists them
as optional dependencies and names each binary in its `process.bin`. Its users install it with npm
alone and never compile. See docs/bridge.md.

The module manifest's schema names the six platforms a binary may be for, as the type
`ProgramPlatform`, so an editor flags any other name in `process.bin`.
