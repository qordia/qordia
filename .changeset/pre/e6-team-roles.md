---
'@qordia/protocol': minor
'@qordia/storage-conformance': minor
'@qordia/storage-provider-kit': minor
'@qordia/storage-server': minor
---

A team's documents can be for one role each. The Storage Protocol v1 gains the query `role` for the
scope `team` and the capability `teamRoles`, and the manifest `auth.roles.admins`, whose users may
write them. `qordia-storage-server` reads the roles from the manifests in `QORDIA_DESKS`
(`createStorageServer` takes them as `desks`). The conformance suite checks them with `--team-desk`,
`--team-role` and two more tokens.

`namespace` of `@qordia/storage-provider-kit` takes an `Owner`, and `checkProvider` checks that
documents of two namespaces have two ETags.
