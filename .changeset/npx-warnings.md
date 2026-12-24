---
'@qordia/cli': patch
---

`npx create-qordia` and `npm install` in a new desk no longer warn of deprecated packages, of
vulnerabilities in the packages `qordia verify` uses, or, on Windows, of how the CLI starts npm. The
CLI's downloads no longer wait without end for a proxy that never answers. `qordia verify` needs
Node.js 22.21 or later, or 24.5 or later, with `--bundle` too.
