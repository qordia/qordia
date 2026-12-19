---
'@qordia/protocol': minor
---

Each app of a desk now has its own cookies and storage, which no other app can read. Apps in the desk
manifest may share theirs by naming the same `session`, and may have to, as they no longer share a
sign-in. What an app stored before is not carried over. With `state.local.mode` `memory`, what pages
store stays off the disk too.
