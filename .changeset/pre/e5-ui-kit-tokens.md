---
'@qordia/ui-kit': minor
'@qordia/module': minor
'@qordia/platform': minor
---

`@qordia/ui-kit` takes its look from the desk's theme tokens, such as `--q-color-border`, in
place of the variables it read before (`--q-text`, `--q-surface`, `--q-border`, `--q-accent`,
`--q-hover`, `--q-radius` and `--q-font`), which a page that set them must rename.
`tokenVar(token)` gives a token's CSS value, with the kit's fallback. A module page's root element has
`data-q-backdrop` while the theme shows a backdrop behind module windows, and the kit then leaves
the page's background clear. `theme.subscribe(handler)` calls back with the look now and each new
one.
