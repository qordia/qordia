---
'@qordia/protocol': minor
'@qordia/module': minor
---

Modules may show some screens of the desk in place of the runtime's own: `contributes.slots`
names `sign-in`, `splash` or `empty-workspace`, and the first module in the desk's order that
fills one shows it. The new permission `auth.signIn`, for modules only, lets the module in the
`sign-in` slot sign the user in with `ctx.auth.signIn()` and `ctx.auth.cancelSignIn()`.
`ModuleInfo.slot` names the slot a page shows, when the desk opened it for `sign-in` or `splash`.
