---
'@qordia/theme': minor
---

New package: Qordia's theme contract for apps. `@qordia/theme/theme.css` is the default theme as
`--q-*` CSS custom properties, `@qordia/theme/tailwind.css` gives Tailwind v4 utilities over them,
`cssVar()` names each token's property, and `@qordia/theme/engine` checks and resolves a theme
package in Node.js with the runtime's own code, compiled to WebAssembly.
