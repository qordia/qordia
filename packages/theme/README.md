# @qordia/theme

Qordia's theme contract for apps. In the desk, every page gets the desk's theme as `--q-*` CSS
custom properties. `@qordia/theme/theme.css` gives pages outside the desk the default theme's,
`@qordia/theme/tailwind.css` gives Tailwind v4 utilities over them, such as `bg-q-surface`, and
`cssVar('color.textMuted')` names a token's property. `@qordia/theme/engine` checks and resolves a
theme package in Node.js with the runtime's own code. See
[ADR 0014](../../docs/adr/0014-theming-and-customisation.md).
