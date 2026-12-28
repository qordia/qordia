---
'@qordia/cli': minor
'@qordia/testing': patch
'@qordia/theme': patch
'@qordia/runtime-win32-x64': minor
'@qordia/runtime-win32-arm64': minor
'@qordia/runtime-darwin-universal': minor
'@qordia/runtime-linux-x64': minor
---

The runtime comes with the licences of the packages of others that it holds, each with where its source
is, in `licenses/THIRD_PARTY_NOTICES.txt` beside its program, or in its app's resources on macOS, with
Qordia's own licences. The About window links to them, in words that the string `aboutNotices` gives. The
npm packages that hold WebAssembly have their own `THIRD_PARTY_NOTICES.txt`, and every npm package has
Qordia's licences.
