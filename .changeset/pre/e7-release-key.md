---
'@qordia/cli': minor
---

A key in `runtime-keys.json` may be retired with `qordia.signed`, the versions it signed: the CLI,
the launcher and the runtime trust it for those versions alone, so the release key can change (see
`docs/security/releases.md`). A key set that lists a key twice is refused. The library's
`signRuntime` takes a `Signer` in place of a private key, as `keySigner(key)` and `pemSigner(pem)`
give, so a key service that never gives out its key can sign a release.
