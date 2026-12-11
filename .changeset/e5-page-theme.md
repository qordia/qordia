---
'@qordia/protocol': minor
'@qordia/sdk-fdc3': minor
---

An app's pages get the desk's theme: every token as a CSS custom property, such as
`--q-color-surface`, in the cascade layer `qordia.theme`, kept current as the mode changes. An app
whose manifest entry sets `theme.inject` to `off` (`AppTheme`) gets none. `ThemeState.variables`
holds the same tokens by custom property. Every window's title bar follows the mode the desk shows.
