---
'@qordia/cli': minor
'create-qordia': minor
'@qordia/runtime-win32-x64': minor
'@qordia/runtime-win32-arm64': minor
'@qordia/runtime-darwin-universal': minor
'@qordia/runtime-linux-x64': minor
'@qordia/protocol': minor
---

Make and run a desk with Node.js alone: `npx create-qordia` writes a desk with two apps linked over
FDC3, in React, Vue, Svelte or plain JavaScript, and `qordia dev` opens it with each app on a Vite
dev server. `qordia run` opens a desk as its users see it, and `qordia add extension <name>
--node | --rust | --dotnet` adds a program the desk starts, from a template.

The CLI runs the signed Qordia runtime: from its cache, from the npm package of this computer's
platform, or downloaded from the release or the mirror `QORDIA_RUNTIME_MIRROR` names, through the
computer's proxy. It checks the release's signature, its version and every file's hash before it
keeps or runs it. A desk names its runtime in the manifest's new `runtime.version`. See
docs/cli.md.

`qordia add theme` now changes only the manifest's `theme`, and keeps the rest as it is written.
