# @qordia/storage-provider-kit

## 0.1.0

### Minor Changes

- ea2e01d: New package. `StorageProvider` is what a provider implements so that `@qordia/storage-server` keeps
  documents in its database. `namespace` and `userKey` name documents as the Rust stores do, and
  `longestNamespace` says how long a name can be. `MemoryProvider` keeps documents in memory, and
  `checkProvider` checks that a provider keeps them as the server needs, against the real database.
  `scanFrom` and `scanPage` make the pages and cursors of a scan in the order of namespace and key. A
  provider package's default export is a `CreateProvider`, which makes the provider from the server's
  environment.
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
  - @qordia/protocol@0.1.0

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
  - @qordia/protocol@0.1.0-rc.2

## 0.1.0-rc.1

### Patch Changes

- Updated dependencies [e413f06]
  - @qordia/protocol@0.1.0-rc.1

## 0.1.0-rc.0

### Minor Changes

- ea2e01d: New package. `StorageProvider` is what a provider implements so that `@qordia/storage-server` keeps
  documents in its database. `namespace` and `userKey` name documents as the Rust stores do, and
  `longestNamespace` says how long a name can be. `MemoryProvider` keeps documents in memory, and
  `checkProvider` checks that a provider keeps them as the server needs, against the real database.
  `scanFrom` and `scanPage` make the pages and cursors of a scan in the order of namespace and key. A
  provider package's default export is a `CreateProvider`, which makes the provider from the server's
  environment.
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
