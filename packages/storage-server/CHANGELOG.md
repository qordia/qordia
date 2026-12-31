# @qordia/storage-server

## 0.1.0

### Minor Changes

- ea2e01d: New package. `qordia-storage-server` serves the Storage Protocol v1 with documents in the database
  of a provider package, chosen with `QORDIA_STORAGE_PROVIDER`. It trusts the tokens of one issuer
  and audience, keeps users apart by the token alone, and refuses documents that desks could not
  read. `createStorageServer` makes one in code. See `docs/storage-server.md`.
- 1538de0: The storage server writes an audit record, one line of JSON on stdout, for each document it writes
  or deletes and each write or delete it refuses: the user from the verified token, the desk and the
  place, never the document or the token. `createStorageServer` takes an `audit` option to hear them
  instead (see `docs/telemetry.md`). A request that the database takes too long over is now
  answered with the code `timeout`, not `unavailable`, still as 503: a write or delete may still be
  done.
  
  Its log, one line for each request, and the line that says where it listens, are now on stderr, so
  stdout holds only audit records.
- 534e734: `qordia-storage-server prune <days>` deletes the documents of users who have not used a desk for so
  many days, and `erase <sub>` all those of one user. The server keeps the day each user last used each
  desk, in the namespace `seen` of the user. `userOf` says whose a namespace is.
- 534e734: A team's documents can be for one role each. The Storage Protocol v1 gains the query `role` for the
  scope `team` and the capability `teamRoles`, and the manifest `auth.roles.admins`, whose users may
  write them. `qordia-storage-server` reads the roles from the manifests in `QORDIA_DESKS`
  (`createStorageServer` takes them as `desks`). The conformance suite checks them with `--team-desk`,
  `--team-role` and two more tokens.
  
  `namespace` of `@qordia/storage-provider-kit` takes an `Owner`, and `checkProvider` checks that
  documents of two namespaces have two ETags.

### Patch Changes

- 5f62cd1: An `If-Match` with a long run of quotes no longer keeps the storage server busy, nor does an issuer's
  or a service's URL with a long run of slashes, or a theme's name with one of dashes.
- 296192d: Each package has a README, and the docs that `qordia mcp` serves have two new guides: saving layouts
  and state, and running your own server. The skill in new desks says how an app keeps state.
- Updated dependencies [16539ab]
- Updated dependencies [63f70b0]
- Updated dependencies [022a552]
- Updated dependencies [b260c5b]
- Updated dependencies [022a552]
- Updated dependencies [022a552]
- Updated dependencies [b260c5b]
- Updated dependencies [b260c5b]
- Updated dependencies [6265f9f]
- Updated dependencies [2676b7c]
- Updated dependencies [63f70b0]
- Updated dependencies [f972fe4]
- Updated dependencies [b260c5b]
- Updated dependencies [83d9856]
- Updated dependencies [83d9856]
- Updated dependencies [3f8581a]
- Updated dependencies [540c9da]
- Updated dependencies [ccf8993]
- Updated dependencies [70eed3f]
- Updated dependencies [c1b6d6c]
- Updated dependencies [ea2e01d]
- Updated dependencies [ea2e01d]
- Updated dependencies [ea2e01d]
- Updated dependencies [ea2e01d]
- Updated dependencies [55840fa]
- Updated dependencies [55840fa]
- Updated dependencies [8866f99]
- Updated dependencies [1538de0]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [e413f06]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [ce2b89d]
- Updated dependencies [2ee7bdb]
- Updated dependencies [e6a1574]
- Updated dependencies [1b11dcb]
- Updated dependencies [1b11dcb]
- Updated dependencies [8ffb62a]
- Updated dependencies [454016f]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [1eb223a]
- Updated dependencies [7dabeb5]
- Updated dependencies [7dabeb5]
- Updated dependencies [7dabeb5]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [296192d]
  - @qordia/protocol@0.1.0
  - @qordia/storage-provider-kit@0.1.0

## 0.1.0-rc.2

### Patch Changes

- 296192d: Each package has a README, and the docs that `qordia mcp` serves have two new guides: saving layouts
  and state, and running your own server. The skill in new desks says how an app keeps state.
- Updated dependencies [83d9856]
- Updated dependencies [83d9856]
- Updated dependencies [3f8581a]
- Updated dependencies [540c9da]
- Updated dependencies [ccf8993]
- Updated dependencies [beb596d]
- Updated dependencies [296192d]
  - @qordia/protocol@0.1.0-rc.2
  - @qordia/storage-provider-kit@0.1.0-rc.2

## 0.1.0-rc.1

### Patch Changes

- Updated dependencies [e413f06]
  - @qordia/protocol@0.1.0-rc.1
  - @qordia/storage-provider-kit@0.1.0-rc.1

## 0.1.0-rc.0

### Minor Changes

- ea2e01d: New package. `qordia-storage-server` serves the Storage Protocol v1 with documents in the database
  of a provider package, chosen with `QORDIA_STORAGE_PROVIDER`. It trusts the tokens of one issuer
  and audience, keeps users apart by the token alone, and refuses documents that desks could not
  read. `createStorageServer` makes one in code. See `docs/storage-server.md`.
- 1538de0: The storage server writes an audit record, one line of JSON on stdout, for each document it writes
  or deletes and each write or delete it refuses: the user from the verified token, the desk and the
  place, never the document or the token. `createStorageServer` takes an `audit` option to hear them
  instead (see `docs/telemetry.md`). A request that the database takes too long over is now
  answered with the code `timeout`, not `unavailable`, still as 503: a write or delete may still be
  done.
  
  Its log, one line for each request, and the line that says where it listens, are now on stderr, so
  stdout holds only audit records.
- 534e734: `qordia-storage-server prune <days>` deletes the documents of users who have not used a desk for so
  many days, and `erase <sub>` all those of one user. The server keeps the day each user last used each
  desk, in the namespace `seen` of the user. `userOf` says whose a namespace is.
- 534e734: A team's documents can be for one role each. The Storage Protocol v1 gains the query `role` for the
  scope `team` and the capability `teamRoles`, and the manifest `auth.roles.admins`, whose users may
  write them. `qordia-storage-server` reads the roles from the manifests in `QORDIA_DESKS`
  (`createStorageServer` takes them as `desks`). The conformance suite checks them with `--team-desk`,
  `--team-role` and two more tokens.
  
  `namespace` of `@qordia/storage-provider-kit` takes an `Owner`, and `checkProvider` checks that
  documents of two namespaces have two ETags.

### Patch Changes

- Updated dependencies [c1b6d6c]
- Updated dependencies [ea2e01d]
- Updated dependencies [ea2e01d]
- Updated dependencies [ea2e01d]
- Updated dependencies [ea2e01d]
- Updated dependencies [55840fa]
- Updated dependencies [55840fa]
- Updated dependencies [8866f99]
- Updated dependencies [1538de0]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [ce2b89d]
- Updated dependencies [2ee7bdb]
- Updated dependencies [e6a1574]
- Updated dependencies [1b11dcb]
- Updated dependencies [1b11dcb]
- Updated dependencies [8ffb62a]
- Updated dependencies [454016f]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [1eb223a]
- Updated dependencies [7dabeb5]
- Updated dependencies [7dabeb5]
- Updated dependencies [7dabeb5]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
  - @qordia/protocol@0.1.0-rc.0
  - @qordia/storage-provider-kit@0.1.0-rc.0
