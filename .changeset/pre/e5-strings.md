---
'@qordia/protocol': minor
'@qordia/theme': minor
---

A desk's manifest may list string packages (`strings`: each a `source` and `integrity`), and a
theme may name a folder of strings (`strings` in `qordia-theme.json`). New types for a string
package's manifest (`StringsManifest`), a catalog of one locale (`Catalog`, `Message`, `Plural`)
and what a module's page gets with `get_strings` (`StringsInfo`: the chain of locales, and its
module's strings in each of them). The desk's own setting `qordia.desk.locale` picks the locale.
Audit records have the new types `strings.loaded` and `strings.rejected`, about a string package
(`strings`).

`validateTheme` also checks the catalogs of a theme's strings folder, as a desk refuses a theme
whose strings are not valid.
