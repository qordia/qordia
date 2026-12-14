---
'@qordia/storage-provider-kit': minor
'@qordia/storage-server': minor
---

`qordia-storage-server prune <days>` deletes the documents of users who have not used a desk for so
many days, and `erase <sub>` all those of one user. The server keeps the day each user last used each
desk, in the namespace `seen` of the user. `userOf` says whose a namespace is.
