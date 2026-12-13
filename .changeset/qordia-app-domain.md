---
'@qordia/cli': patch
---

`qordia audit verify`, given no files, reads them from the runtime's new folder, named
`app.qordia.desktop` after the project's domain where it was `dev.qordia.desktop`. The `$schema`
address of a manifest, module, theme or catalog is now under `https://qordia.app/schemas/`.
