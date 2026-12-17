---
'@qordia/protocol': minor
---

A module may be an extension: its `qordia-module.json` gives `process` in place of `main`, a
binary for each platform (`bin`, by Node.js platform name) or a script for Node.js (`node`), which
the runtime starts and which joins the desk over its local bridge. `main` is no longer required:
a module gives exactly one of the two. The platform manifest's new `extensions` lists them, with
the same entries as `modules`, from packages or folders beside the manifest only (see
`docs/manifest.md#extensions`).
