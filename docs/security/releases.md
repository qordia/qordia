# How releases are signed

Every computer that runs Qordia takes a runtime only if Qordia's release key signed it. This page
says where that key is, who can use it, what a computer trusts, and how the key changes, as
[ADR 0022](../adr/0022-release-key.md) decided; how each file of a release shows where it was
built and from what; who can list our MCP server; the licences a release carries; and how what it is
built from is chosen.

## What is signed

A release of the runtime is one statement, `qordia-runtime-<version>.json`, of every file of the
runtime for each platform, with its SHA-256 hash and size, and the earlier versions it withdraws.
Its signature, `qordia-runtime-<version>.json.jws`, is an ES256 JSON Web Signature whose protected
header names the version in `qordia.runtime`, so it cannot pass for another version's or for a
signed desk's. The CLI checks it before it keeps or starts a runtime, the launcher before it keeps
one, and a runtime before it takes an update ([ADR 0021](../adr/0021-releases-and-updates.md)).

## What is attested

The Release workflow also has GitHub attest how each file of a release was made. An attestation is
signed through Sigstore with the identity of the workflow's run, not with the release key, and
GitHub keeps it:

- Provenance ([SLSA](https://slsa.dev/spec/v1.1/provenance) v1) of every file of the GitHub
  release, of `SHA256SUMS` and of every npm package: the repository, workflow, tag, commit and run
  that built it, on GitHub's runners.
- A [CycloneDX](https://cyclonedx.org) SBOM of what each file holds, all of them in the release's
  `qordia-sboms-<version>.tar.gz`. `npm.cdx.json` describes our
  npm packages, with what the copilot's page holds; `qordia-runtime-<platform>.cdx.json` each platform's runtime, of the crates built
  for it; and `qordia-launcher-win32-<arch>.cdx.json` each Windows launcher. The MSIs hold a runtime
  and a launcher, so both describe them. The crates' SBOMs list build dependencies too, as some of
  them build C code into the program, such as OpenSSL's and SQLCipher's.
- Provenance of each service image and of the Helm chart, kept beside it in GHCR.

The release holds the attestations of its files in `attestations.jsonl`, one Sigstore bundle a line.
A tag's release is published only once `gh attestation verify` accepts every file's. Only reviewed
code is attested: a tag's, or the default branch's in a run started by hand. npm packages also carry
npm's own provenance: npm publishes them with the workflow's identity, which each package trusts
(trusted publishing), and no token.

## The MCP Registry

A tag's release also lists `@qordia/mcp-server` in the
[MCP Registry](https://registry.modelcontextprotocol.io), as `io.github.qordia/mcp-server`. The registry
takes the identity of the workflow, and no token. It lets any workflow of the `qordia` organization with
`id-token: write` list servers under `io.github.qordia/`, and checks that the npm package names the same
server in its `mcpName`. A version once listed can be hidden, but not removed.

## The licences it carries

The runtime holds the code of some hundreds of open-source packages. `THIRD_PARTY_NOTICES.txt` lists
each one with its version, its licence and where its source is, and gives the texts of the licences.
It is in the runtime's folder `licenses`, or in its app's `Contents/Resources/licenses` on macOS, with
Qordia's own licences, so every download of the runtime has it, the signed statement lists it, and the
About window links to it. A Windows launcher's packages are in the file of the runtime that its MSI
installs. The images of the state service and the admin service have theirs in
`/usr/share/doc/qordia`, and the npm packages with WebAssembly (`@qordia/cli`, `@qordia/testing` and
`@qordia/theme`) beside their `package.json`.

`tools/release/notices.mjs` writes the files as a release is built, from the licence files in each
package. `cargo xtask check notices` fails when a package comes without one and has no licence whose
standard text we have.

## Checking a download

With the [GitHub CLI](https://cli.github.com), check that a file was built by the Release workflow
from the tag of its version, and see its SBOM. Name the tag: a run started by hand on the default
branch attests its files too, and they are no release.

```sh
release=(--repo qordia/qordia --signer-workflow qordia/qordia/.github/workflows/release.yml
  --source-ref refs/tags/v0.2.0 --deny-self-hosted-runners)
gh attestation verify qordia-0.2.0-x64.msi "${release[@]}"
gh attestation verify qordia-0.2.0-x64.msi "${release[@]}" \
  --predicate-type https://cyclonedx.org/bom --format json
gh attestation verify oci://ghcr.io/qordia/storage-server:0.2.0 "${release[@]}"
```

With Node.js alone, 22.21 or later, or 24.5 or later, `qordia verify` checks the provenance of each
file and lists the SBOMs that describe it, and takes where and how it was built from the certificate
that signs it, as `gh` does; `--source-ref` names the tag they must be built from, any `v<version>`
if left out:

```sh
npx @qordia/cli verify qordia-0.2.0-x64.msi qordia-0.2.0-x64-user.msi --source-ref refs/tags/v0.2.0
```

It asks GitHub once a file, which answers 60 questions an hour from a computer without a token in
`GH_TOKEN` or `GITHUB_TOKEN`, and Sigstore's TUF repository for its trusted keys, which it keeps in
the CLI's cache folder, through the proxy `HTTPS_PROXY` names. On a computer that cannot reach
GitHub's API, give either command `--bundle attestations.jsonl`, from the release. `sha256sum
--check --ignore-missing SHA256SUMS` checks files against the release's list.

## Where the key is

The key is an AWS KMS key of type `ECC_NIST_P256`, for signing only. It never leaves KMS, and no one
holds a copy, maintainers included. The Release workflow's signing job asks KMS to sign:

- It runs only for a tag, in the GitHub environment `release-signing`, after a maintainer approves
  it. No other job runs in that environment.
- It takes an IAM role through GitHub's OpenID Connect, with no stored AWS credential: the runner's
  AWS CLI swaps the job's token for the role's credentials, with no action. The role trusts only
  tokens for the `release-signing` environment of `qordia/qordia`, and may only sign with the active
  key and read its public part.
- It runs the release's signing bundle from a clean checkout, with no dependency installed, and
  checks each signature against the key's public part before it uses it.

AWS CloudTrail records every signature, with the role and the run that asked for it.

## What a computer trusts

The CLI, the launcher and the runtime are built with `packages/cli/runtime-keys.json`, a JSON Web
Key Set of the keys they trust. It always holds two keys: the active key, which signs, and the
next key, which nothing has signed with yet. A retired key carries `qordia.signed`, the versions it
signed: it is trusted for those alone, so the releases it signed still check, and nothing else it
signs does.

```json
{
  "keys": [
    { "kty": "EC", "crv": "P-256", "kid": "…", "x": "…", "y": "…", "qordia.signed": ["0.3.0"] },
    { "kty": "EC", "crv": "P-256", "kid": "…", "x": "…", "y": "…" },
    { "kty": "EC", "crv": "P-256", "kid": "…", "x": "…", "y": "…" }
  ]
}
```

The workflow refuses to sign a tag unless the file holds a key besides the one signing that is not
retired. So every release ships the key that will sign after it.

## Changing the key

Every two years, the key changes in two releases:

1. Create a new KMS key, as below, to follow the next key, and add its public part to
   `runtime-keys.json`. Retire the active key with `"qordia.signed"`: every version it signed,
   this one included. Release: the active key signs it one last time.
2. Let the fleet take that release: the [admin service](../admin-service.md) shows how many run it.
3. Give the role the right to sign with the key that was next, and take it away from the old one.
   Set `QORDIA_RELEASE_KMS_KEY` to the key that was next. Release: that key signs it.
4. Once every supported release lists the old key as retired, schedule its deletion, with KMS's
   default waiting period of 30 days.

A computer on a release from before the signing key was listed cannot take the newer releases, and
a launcher that old fetches no version that they sign for a desk that pins it. Both need an
installer of a newer release: launchers are updated only by installers.

## If the key may have leaked

KMS keys cannot be copied, so a leak means someone could have asked KMS to sign. CloudTrail shows
every signature. If one was not a release's:

1. Take the role's right to sign with the active key away at once.
2. Give it the next key, which every computer already trusts, and set `QORDIA_RELEASE_KMS_KEY` to
   it.
3. In `runtime-keys.json`, retire the old key with `"qordia.signed"`, the versions it signed
   before the leak, and add a new next key.
4. Add any version signed since the leak to `tools/release/withdrawn.json`, and release. Computers
   leave a withdrawn version once they take the release that withdraws it.
5. Tell IT to block the withdrawn versions with the policy `AllowedRuntimeVersions` meanwhile,
   and publish a security advisory.

If the next key may have leaked, release with it dropped from `runtime-keys.json` and a new next
key in its place. A key scheduled for deletion by mistake can be restored during its waiting period;
once it is gone, act as if it leaked.

## Dependencies

A release is built only from the versions in `Cargo.lock` and `pnpm-lock.yaml`, and those change
only by a reviewed pull request:

- **Updates.** Each week Dependabot opens one pull request an ecosystem (npm, Rust crates, GitHub
  Actions and the images' base) with the minor and patch versions at least seven days old, and
  one for each major version. Security updates do not wait the seven days. Some major versions
  move only by hand, so `.github/dependabot.yml` ignores them: TypeScript, Vite (the site's
  VitePress 1 runs on Vite 6), Node.js's types (with the oldest Node.js we support), syn and
  prettyplease (together), the `windows` crate (with Tauri's), and the images' Rust (with
  `rust-toolchain.toml`) and Node.js (from one LTS line to the next).
- **Pins.** The workflows name each action by its commit, and the Dockerfiles each base image by its
  digest, as a tag can move to other code. Dependabot moves both. A fix in a base image therefore
  reaches our images only once its pull request is merged. The images' Rust it leaves alone, so
  change that tag and its digest together.
- **Age.** pnpm takes no version under three days old (`minimumReleaseAge` in
  `pnpm-workspace.yaml`), even for a package added by hand, which leaves time for a malicious
  one to be found and taken down. It refuses a lockfile that holds one too. A fix of an advisory
  that cannot wait goes in its `minimumReleaseAgeExclude` as `<name>@<version>`, with why, until
  it is three days old.
- **Audits.** `cargo xtask check vet` passes only if each crate, at its version, has been audited
  by us or by an organisation that `supply-chain/config.toml` imports the audits of (Mozilla,
  Google, the Bytecode Alliance, Zcash, ISRG and Embark), or is exempted there. A new crate, or a
  new version, needs `cargo vet certify` once someone has read it, or `cargo vet add-exemption`
  with the reason it is accepted unread. The crates there when this began are exempted. The check
  uses the imported audits in `supply-chain/imports.lock` alone, so a Dependabot pull request of
  crates fails it until a maintainer runs `cargo vet` on its branch, which fetches the newest, and
  commits what it changes.
- **Advisories.** `cargo xtask check deny` fails on any advisory against a crate of the runtime
  on Windows, macOS or Linux, and `cargo xtask check audit` on a high or critical one against any
  npm package in `pnpm-lock.yaml`, as the published packages bundle some that they do not depend
  on. One that does not apply goes, with why, in `deny.toml`'s `ignore` for a crate, or in
  `pnpm-workspace.yaml`'s `auditConfig.ignoreGhsas` for an npm package. The Security workflow
  runs both each day, so an advisory published after the last commit fails too. OpenSSF
  Scorecard counts one of any severity, so each that we accept goes in `osv-scanner.toml` as well.
- **Code scanning.** CodeQL checks each pull request and `main`. The Scorecard workflow
  publishes [OpenSSF Scorecard's](https://scorecard.dev/viewer/?uri=github.com/qordia/qordia) checks
  of how the repository is run.

## Setting it up

For maintainers, once, and again for each new key. Nothing here goes in the repository but public
keys.

1. Add GitHub's OpenID Connect provider to the AWS account, `token.actions.githubusercontent.com`
   with the audience `sts.amazonaws.com`.
2. Create each key:

   ```sh
   aws kms create-key --key-spec ECC_NIST_P256 --key-usage SIGN_VERIFY \
     --description "Qordia release key 1"
   aws kms create-alias --alias-name alias/qordia-release-1 --target-key-id <key id>
   ```

3. Print each key's public part and add it to `packages/cli/runtime-keys.json`:

   ```sh
   pnpm build
   node tools/release/kms-key.mjs <key ARN>
   ```

4. Create the IAM role that the signing job takes. Its trust policy allows
   `sts:AssumeRoleWithWebIdentity` from the provider when the token's `aud` is `sts.amazonaws.com`
   and its `sub` is `repo:qordia@365522168/qordia@1480372994:environment:release-signing`. GitHub
   names the repository and its owner by their ids as well, which
   `gh api repos/qordia/qordia/actions/oidc/customization/sub` gives as `sub_claim_prefix`. Its
   only permissions are `kms:Sign` and `kms:GetPublicKey` on the active key's ARN.
5. Create the repository's environment `release-signing`, with the maintainers who approve
   releases as its required reviewers and only tags as its deployment branches. Set its variables
   `AWS_ROLE_ARN`, the role's ARN, and `QORDIA_RELEASE_KMS_KEY`, the active key's ARN. Neither is
   a secret.
6. For npm: have each of our packages trust the publishing job, with npm 11.15 or later and an
   account with two-factor authentication that may publish it. Then delete the token that
   published them before, `NPM_TOKEN`. npm trusts the job only for a package it has, so before the
   release that adds a package, publish its first version by hand and have it trust the job too:
   the workflow refuses a release with a package npm does not have.

   ```sh
   npm trust github <package> --file release.yml --repo qordia/qordia --env release --allow-publish
   ```

   npm drops a new trust that no publish uses
   [within two days](https://docs.npmjs.com/trusted-publishers), and Publish then fails at that
   package with a 404. A release publishes only the packages whose version changed, so give a
   package its trust in the two days before the first release that changes it. If one has lapsed,
   remove it, add it again as above, and re-run the failed job, which skips what npm already has:

   ```sh
   npm trust list <package>
   npm trust revoke <package> --id <id>
   ```

7. In the repository's settings, turn on immutable releases, so a published release's files and
   tag cannot change; secret scanning with push protection; Dependabot security updates;
   CodeQL's default setup; auto-merge; and a ruleset on `main` that requires the check `CI passed` and
   CodeQL's results. Codecov needs its GitHub app on the repository, and no token.
