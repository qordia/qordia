---
'@qordia/protocol': minor
'@qordia/cli': minor
---

Machine policy has two new settings, `UpdateMode` (`off`, `managed` or `self`) and
`UpdateChannel` (`stable` or `beta`): which versions of Qordia are fetched for the user, beside
those installed, and where updates come from. `@qordia/protocol`'s `Policy` type has them, and
`qordia validate` checks them. See `docs/policy.md`.
