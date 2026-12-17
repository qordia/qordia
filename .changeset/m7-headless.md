---
'@qordia/cli': minor
---

`qordia-shell --headless --manifest <file|URL>` runs a desk without windows, for continuous
integration and for testing services against a desk: its desktop agent, its local bridge and its
extensions run, and it opens no window, no webview, no tray icon and no dialog, and saves no layout.
A desk that would wait for a person, or whose modules intercept broadcasts, does not start
headless: the runtime ends with exit code 1 and says why on stderr. See
`docs/bridge.md#a-desk-without-windows`.
