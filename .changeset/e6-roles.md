---
'@qordia/protocol': minor
---

An app or a module in the desk manifest can list the `roles` it is for, from `auth.roles.grants`. For
users without one of them the desk is as if it did not list the app or module. The desk works the
roles out again whenever the provider sends a new ID token.
