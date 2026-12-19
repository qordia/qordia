---
'@qordia/cli': minor
'@qordia/theme': minor
---

Add `qordia add theme <package> [--manifest <qordia.json>]`. It checks the one version of a theme
npm's registry lists, as `qordia theme validate` checks a folder, with what the registry says of it,
and if the runtime would load it, installs that version where npm keeps the desk's packages, with no
install script run, and names it as the desk's theme. `@qordia/theme/engine` adds
`validateTarball()`, which checks a theme's `.tgz` against its integrity, and `checkPackageJson()`.
A theme or a string package may no longer list dependencies in its `package.json`, nor hold an
`npm-shrinkwrap.json` or a `node_modules` folder, and a pinned package's `.tgz` may no longer hold
one path twice or anything after the end of its archive: the runtime and `qordia theme validate`
refuse them.
