---
'@qordia/cli': patch
'@qordia/storage-conformance': patch
'@qordia/storage-server': patch
---

An `If-Match` with a long run of quotes no longer keeps the storage server busy, nor does an issuer's
or a service's URL with a long run of slashes, or a theme's name with one of dashes.
