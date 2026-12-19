---
'@qordia/platform': minor
'@qordia/module': minor
'@qordia/react': minor
'@qordia/testing': minor
---

`theme` gives the desk's look: `get()`, `onChange(handler)` for each new look, and `setMode(mode)`
for the user's mode, which rejects with `permission_denied` when machine policy locks it. Modules
have it as `ctx.theme`, and React as `useTheme()`. The platform also exports `ThemeState`,
`ThemeMode` and `ModeChoice`. A test desk's `setSystemLook({ dark, highContrast, reducedMotion })`
says what its system asks for, and every page hears of the look that follows.
