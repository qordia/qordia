---
'@qordia/protocol': minor
'@qordia/cli': patch
---

Adds `RuntimeChannel`, the file at `https://qordia.app/releases/<channel>.json` that names the
newest release of the runtime on a channel, which a runtime the launcher started reads to learn of
an update. A runtime release's statement and a channel's file may now hold fields and platforms a
reader does not know, which it ignores, so that a later release may add some without breaking the
CLIs and runtimes already installed.
