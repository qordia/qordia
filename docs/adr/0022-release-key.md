# 0022: The release key in a key service, the next key in each release, and how keys retire

- Status: accepted
- Date: 2026-12-20
- Milestone: E7
- Changes: the build plan's E7 signing key task (AWS KMS rather than an HSM of our own, and a
  retired key is trusted for the versions it signed, not until a date)

## Context

Every release of the runtime is one statement of its files, signed with ES256, and the CLI, the
launcher and the runtime take a release only if a key they were built with signed it (ADRs 0020
and 0021). Until E7 that key was a PEM file in the GitHub secret `QORDIA_RELEASE_KEY`. Anything
that reads that secret, such as a changed workflow that runs in the `release` environment, can sign
a runtime that every computer takes. And the key could not be changed: a launcher trusts only the
keys it was built with, so a release signed by a new key would reach no computer.

## Decision

- **The key never leaves a key service.** It is an AWS KMS key, `ECC_NIST_P256` for `SIGN_VERIFY`.
  The signing job takes an IAM role through GitHub's OpenID Connect, which only a run in the
  `release-signing` environment of this repository may take, after a maintainer approves it. No
  other job runs in that environment, so publishing, in `release`, cannot sign. The role may sign
  with the active key and read its public part, and nothing else. No AWS credential is stored
  anywhere. The runner's AWS CLI swaps the job's token for the role's credentials, and
  `tools/release/kms.mjs` signs through it, with no action or SDK, so nothing new runs beside the
  key: it sends the SHA-256 digest, turns KMS's DER signature into the 64 bytes a JSON Web
  Signature holds, and checks it against the key's public part before using it.
- **Each release ships the next key.** There are two KMS keys: the active one, which signs, and
  the next, which nothing may sign with yet. Both public parts are in
  `packages/cli/runtime-keys.json`, so every CLI, launcher and runtime trusts the next key before it
  signs anything. `sign.mjs` refuses a tag unless that file holds a key besides the one signing that
  is not retired.
- **A retired key signs only what it signed.** A key in `runtime-keys.json` is retired by
  `qordia.signed`, the list of the versions it signed: a CLI, launcher or runtime that has that file
  trusts it for those versions alone, so the releases it signed still check, and nothing else it
  signs does, whatever version it claims. `qordia-policy` applies the list when it reads the set
  (`key_set`), so every place that checks a release does the same, and refuses a set that lists a
  key twice. A list, not a date or a version from which it stops, so that neither a computer's
  clock nor a version that was never released lets a retired key sign again.
- **Rotation every two years, or at once on suspicion,** in two releases: the last that the active
  key signs, which retires it, listing the versions it signed, this one included, and lists a new
  next key; and the first that the key that was next signs. [How releases are
  signed](../security/releases.md) gives the steps. A computer, or a launcher, which only an
  installer updates (ADR 0021), on a release from before the signing key was listed needs an
  installer of a newer one.
- **From the PEM key to KMS.** `0.1.0-rc.1` is signed by the PEM key one last time, and lists it
  with `qordia.signed: ["0.1.0-rc.0", "0.1.0-rc.1"]`, beside both KMS keys. `0.1.0-rc.2` is the
  first release KMS signs. `0.1.0-rc.0` knows nothing of `qordia.signed` and trusts only the PEM
  key, so it updates to `rc.1` and, from there, to `rc.2`; a launcher that `rc.0` installed fetches
  no pin of `rc.2` until an installer of `rc.1` or later replaces it. Then the secret is deleted.

## Consequences

- No one, maintainers included, can copy the key, and a signature needs an approved run of the
  `release-signing` environment. AWS CloudTrail records each signature.
- Releasing depends on AWS: an outage there delays a release, not an install or an update of one
  already out. KMS costs about a dollar a month for each key.
- A pull request's run, and a fork's, still signs with a key made for the run, as no role is
  theirs to take.
- Runtimes before `0.1.0-rc.1` ignore `qordia.signed`, so they trust the PEM key until they update.
  That is why the move to KMS happens while the only such runtime is a release candidate.
- KMS deletes a key only after a waiting period, of 30 days for ours, so a key deleted by mistake
  can be restored. A key lost for good is replaced by the next one, as on suspicion.
