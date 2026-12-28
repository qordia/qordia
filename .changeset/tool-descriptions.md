---
'@qordia/protocol': patch
'@qordia/runtime-win32-x64': patch
'@qordia/runtime-win32-arm64': patch
'@qordia/runtime-darwin-universal': patch
'@qordia/runtime-linux-x64': patch
---

The desk describes its tools `open_app` and `raise_intent` to agents more plainly: which of the two opens
an app, and that nothing is done yet when `raise_intent` answers with a list of apps. A small model such
as `qwen3:8b` often took that list for success.
