# 0021: Releases, installers, side-by-side runtimes and updates

- Status: accepted
- Date: 2026-12-18
- Milestone: M9
- Changes: the build plan's M9 tasks (no Authenticode or notarisation for the first releases, our
  own updater instead of the Tauri updater plugin, Linux only if it builds, Fixed Version WebView2
  through Microsoft's policy) and E7's updater tasks, which this decision replaces
- Amended: 2026-12-20, E7 (update rings and a mirror, under Updates); 2026-12-21, E7 (attestations
  and trusted publishing, under Releases); 2026-12-29 (the MCP Registry, under Releases)

## Context

M8 made the runtime a signed folder that the CLI fetches, verifies and runs. M9 has to ship it: build
it for each system, publish it, install it for a pilot's users, keep several versions so each desk
can pin one, and update it. Three things shape the design:

- **Side by side.** A desk names its runtime (`runtime.version`), so a computer keeps several runtime
  versions, and an update adds a version without removing the one a desk still pins.
- **One trust root.** The CLI already trusts one kind of signature: the ES256 statement of a release,
  checked against keys built in (ADR 0020). A second key and format for updates would be a second
  thing to guard, rotate and get wrong.
- **IT installs for everyone.** A machine-wide install is managed: IT decides which versions exist,
  with MSI or PKG, and a user cannot add trust to it.

## Decision

### A release

- **Versions come from Changesets alone.** `@qordia/cli`, `create-qordia`, `@qordia/mcp-server` and
  `@qordia/runtime-*` move together, so the CLI's version is the runtime's, names the tag
  `v<version>`, and is the version of the MCP server that `qordia add agent` sets a client up with. A
  pre-release goes `0.1.0-rc.0`, `0.1.0-rc.1` (a new changeset each time), then `0.1.0`. After
  `changeset version`, `pnpm version-packages` copies that version into the workspace's
  `Cargo.toml`, which Tauri reads as the `tauri.conf.json` files name no version, and the release
  workflow fails if it differs from the tag. Qordia's own modules ship inside the runtime, so it
  also gives each one's `qordia-module.json` its package's version and an `engine` of the
  runtime's minor version, such as `~0.1.0`, and bundles them again.
- **Builds hold no secrets.** `release.yml` builds the runtime, the launcher and the installers for
  win32-x64 (`windows-latest`), win32-arm64 (`windows-11-arm`) and darwin-universal
  (`macos-26-intel`, while GitHub's Apple silicon runners are scarce), and, while it
  builds, linux-x64 as the runtime and its npm package alone. A job packs our npm packages, writes
  CycloneDX SBOMs of them (`pnpm sbom`) and of each platform's runtime and launcher
  (`cargo-cyclonedx`), and bundles `tools/release/sign.mjs`, with the
  CLI's `runtimeStatement`, `signRuntime` and the check `tools/release/pack.mjs` makes of a package,
  into one file with esbuild (`bundle.mjs`). A run started by hand builds everything and publishes
  nothing.
- **Approved jobs sign and publish, and install nothing.** They run in GitHub environments that need
  a maintainer's approval, from a checkout and the build jobs' artifacts: signing in
  `release-signing`, which alone reaches the release key (in KMS since E7, ADR 0022), and publishing
  in `release`, which reaches npm. The signing job runs the bundle: one statement of every
  platform's files, each platform's npm package and the files a launcher fetches. It refuses a key
  that the commit's `runtime-keys.json` does not hold, and a tag's run never signs with a key made
  for the run, as a pull request's does. The MSIs are built after it, as they hold the signed
  statement, so publishing is a second approved job, `publish.mjs`: in this order, it creates the
  GitHub release as a draft with every asset and `SHA256SUMS`, publishes the `@qordia/runtime-*`
  packages, publishes the release, and publishes the other packages, the CLI and `create-qordia`
  last. So no CLI is on npm before the runtime it fetches. Each step skips what is already done, so
  a failed run is run again. A pull request's run tries it with `--dry-run`, which checks every file
  is there, has npm check each package and publishes nothing. npm publishes with the job's identity,
  which each package trusts (trusted publishing), adds provenance and takes no token; a pre-release
  goes to the `next` tag once npm has a stable version of the package, and to `latest`, which `npx`
  takes, until then. After it, jobs push the service images and the Helm chart to GHCR, another
  runs the quick start from npm on runners with no Rust, and another lists `@qordia/mcp-server` in
  the MCP Registry. It makes the listing from the package's `package.json`, so there is no
  `server.json` to keep in step, and asks the registry's API itself, so no program it downloads runs
  beside the job's identity.
- **Every file is attested (E7).** Before publishing, jobs have GitHub attest, through Sigstore and
  with the run's identity, the provenance of every file and npm package and each SBOM of the files
  it describes, and check them all with `gh attestation verify`: a tag is published only if they
  pass. A run started by hand on the default branch does the same; no other run attests anything.
  The images and the chart are attested as they are pushed. [How releases are
  signed](../security/releases.md#what-is-attested) says what each covers.
- **Only the statement is signed, for now.** Windows binaries carry no Authenticode signature and
  macOS ones are not notarised. The CLI's download is checked by the statement, which is what
  protects it. Installers downloaded in a browser warn the user (SmartScreen on Windows; on macOS,
  Privacy & Security, **Open Anyway**); installers IT deploys do not. SignPath Foundation signs
  Windows binaries once a release has users, and notarisation waits for an Apple Developer account.

### The launcher and side-by-side runtimes

- **The launcher** (`apps/launcher`) is a Tauri app with no window, as macOS sends links only to an
  app. It owns `qordia://` where it is installed, picks a runtime for each desk, and starts it.
- **Who owns what.** `qordia-policy` owns what a release is: `verify_release`, and now the check
  that a folder holds exactly the files its statement lists, each of its size and SHA-256, which the
  CLI calls through `qordia-adapter-cli-wasm`. The new domain crate `qordia-releases` owns which
  installed version runs, when to fetch one and when to remove one, with the `RuntimeStore` port; it
  holds no cryptography. The use cases are in `qordia-runtime::releases`, over the `Fetch` port and
  the `Runs` port, which starts a kept runtime's program and tells how it ended.
  `qordia-adapter-releases` keeps the folders and starts programs. The launcher's trusted keys are
  `packages/cli/runtime-keys.json`, built in; only a debug build takes a test key, and a test place
  for the user's folder. The launcher reads machine policy as the runtime
  does, and opens nothing while it cannot. It logs into the runtime's logs folder, which
  diagnostics collect.
- **One layout, one check.** Every kept runtime has the CLI's layout: the folder `runtime/` beside
  the statement and its signature. Each start checks the signature and the size of each file,
  wherever the runtime is kept. Where it is kept decides only who removes it:
  - an installer's (`<install>\runtimes\<version>`, or
    `/Library/Application Support/Qordia/runtimes/<version>` on macOS), only that installer;
  - the user's (`%LOCALAPPDATA%\Qordia\runtimes\<version>`,
    `~/Library/Application Support/Qordia/runtimes/`), the launcher's cleanup.

  The user's are apart from the CLI's cache, which may be emptied at any time, as these are what
  desks run on, offline too.
- **How the launcher learns the pin.** From the desk's file, or, for a desk at a URL, from the
  runtime's kept copy of its manifest (ADR 0017), so it fetches nothing the runtime fetches again.
  Without a copy, it fetches a desk that `--manifest <url>` names, from where policy lets a desk
  open, so only such a desk's first start fetches the manifest twice; an unsigned one, of which no
  copy is kept, is fetched twice each time. A desk a link names, which any web page may open, is
  never fetched before its user confirms it: without a copy it opens on the newest version. A
  sign-in's link has no pin, as any runtime hands it to its desk. A pin changed on the server takes
  effect at the desk's next start; until then the runtime that opens it warns, as below.
- **Which runtime starts.** A desk that pins a version gets it; if it is missing it is fetched and
  verified, unless `UpdateMode` is `off`. Otherwise, or if that fails, the newest version allowed
  starts, and it warns, as today: a desk is never locked out. A desk without a pin gets the newest
  version on its channel. `AllowedRuntimeVersions`, through `qordia-policy`'s own check, filters
  every choice, and a version marked bad is never chosen.
- **Two runtimes run at once.** Each desk's single-instance lock is its own identifier (ADR 0002),
  never the version, so two desks on two versions both run, and a sign-in link reaches its desk
  through whichever version the launcher hands it to. So the single-instance plugin's `semver`
  feature stays off, and a plugin update that changes how it hands over is a breaking change.
- **Links.** The launcher passes a `qordia://launch` link to the runtime as the link, never as a
  manifest path, so the runtime still asks the user before it opens a desk from a link. It passes
  its own arguments on and adds `--from-launcher=user` or `--from-launcher=computer`, who it was
  installed for, from which the runtime takes `UpdateMode` where policy sets none, as the launcher
  does. On Windows the MSI registers `qordia://` for the launcher it installs, for the user or for
  every user, and the last version removed takes it away. A runtime started directly registers
  itself only where no launcher is installed, and a runtime the launcher started never does. Where
  one is installed for every user, the launcher and a runtime started directly remove the user's own
  registration, which would come first. On macOS each `Qordia.app` declares it too, as a developer with only the CLI signs in through it;
  there a runtime started by a link without `--from-launcher` hands the link to an installed
  launcher. The launcher's bundle id is `app.qordia.launcher`; it reads the runtime's policy domain.
- **What the launcher remembers** is one small file per fact under `facts/` in the user's folder:
  `verified/<v>`, `bad/<v>`, `up/<v>` and `checked/<channel>`, each holding when it was last
  recorded. Its name is the fact, so one whose time cannot be read still counts. Two launchers and
  the updaters of two runtimes add facts at once, and none overwrites another's. Each kind keeps
  its 257 highest versions, one more than the launcher counts, so every version below the 256
  highest marked bad still counts as bad. A copy is written beside its folder and moved into place
  whole, and moved aside before it is removed, so none is ever half there. A folder of copies that
  cannot be read, or holds over 1024 entries, is passed over; a folder of facts that cannot be
  read is an error, as a version marked bad must never run. The runtime adds `up/<v>` when its
  desk is up, which is also when E9's watcher starts watching it. The launcher waits until the
  runtime ends or its desk is up, for at most ten minutes, as the user may confirm the desk and
  sign in first; a crash after that is not marked. A crash before `up`, of a version never up on
  this computer, marks it bad and starts the one before it, if another kept version passes its
  check and may run. A crash is what Windows ends a program with for what it did, a panic, or a
  signal on macOS that no one sent to end it, the rule E9's watcher follows too. A version that
  ran here is not a bad update, so one crash does not remove it for good, and a desk with no other
  version is not locked out. An error the runtime reports, such as a bad manifest or a policy
  refusal, is not a crash, nor is a runtime that hands over to its desk running already. After a
  start, the cleanup runs, keeping each version whose program a process of this computer runs; if
  the processes cannot be read, nothing is removed. A copy that is not whole or fails its check is
  removed from the user's folder and passed over where an installer keeps it. It fails its check
  when its files are not those its statement lists, or it is not the release it says: its
  signature is not of its statement, or it is of another version. One that cannot be checked is
  passed over and kept, as fetching it again gives the same: it cannot be read now, such as a file
  another program has open; a key not trusted here signed it, or it is in a form this build does
  not take, as a later release's may be; or the keys trusted here cannot be read. What cannot be
  removed or recorded is a warning, never a reason a desk does not open.

### Updates

- **Not the Tauri updater plugin.** It could make its requests through `Network`, but it installs
  in place: it runs the new installer or replaces the `.app`, which removes the version a desk pins,
  and it brings a second key in another format. An update is the release the CLI verifies, installed
  beside the others.
- **When.** Only a runtime the launcher started, with `UpdateMode` `self`. A minute after its desk
  is up, then every 6 hours, unless the fact `checked/<channel>` says another runtime of the same
  user checked within 6 hours, it reads `https://qordia.app/releases/<channel>.json`
  (`schemas/runtime-channel.v1.json`). Its readers, like a statement's, ignore a field they do not
  know, as every version ever shipped reads them. A version not above the highest verified on the
  channel ends the check there. A newer one is fetched and verified through `Network` and installed
  beside the others, in the user's folder, and the runtime records `update.applied` or
  `update.rejected`. The next start uses it; a running desk is not touched. The runtime looks each
  hour whether a check is due, for a year at most. A release refused is fetched and refused again at
  the next check: its signature is checked before its `.tgz` is fetched, and a mark that held it
  back would also hold back a release this version cannot judge yet, such as one signed by a newer
  key. `site.yml` writes the channel files from the published releases
  (`tools/release/channels.mjs`): `stable` takes no pre-release, and `beta` the newer of the newest
  pre-release and the newest stable. The release workflow starts it once it publishes a release.
  E7 adds rings and a mirror, below.
- **Downgrades.** The channel file is not signed, so a hostile or stale copy can hold updates back
  (not prevented here), offer something false (it fails verification) or offer an older version: one
  at or below the highest version on the channel this user ever verified is refused before anything
  is fetched. Stable compares with stable releases only, so a user back from beta still gets stable
  updates below the pre-release they tried. A version with build metadata is refused, as semver
  would compare it above the same release without. The signature names its version in a protected
  header, so one release cannot pass as another. That is what the Tauri plugin's
  `requireSignedVersion` does against CVE-2026-95625.
- **Pins and withdrawn versions.** A desk may pin an older signed version, and gets it. A release
  whose hole is known is withdrawn: the statement of each later release lists the versions it
  withdraws (`withdrawn` in `schemas/runtime-release.v1.json`), and each verified statement adds
  them to `bad/<v>`, so no pin, channel or rollback chooses them. Before it chooses, the launcher
  checks each kept copy no release was verified of, so that an installer's version that never ran
  withdraws too. Past 256 versions marked bad, every version below the lowest of the 256 highest
  counts as bad. `AllowedRuntimeVersions` is IT's floor and ceiling.
- **Rollback** fetches nothing: it picks among versions already verified and installed, so it is not
  a downgrade. It happens on its own after a crash before `up`, and by hand with
  `qordia-launcher --rollback`, which marks the newest bad.
- **Cleanup.** Fetched versions that have not started in 30 days, or of which nothing is recorded,
  are removed, except the newest on each channel that policy allows, the newest of those that were
  up here, which a rollback needs, and any a running desk uses; a fetched copy of a version an
  installer keeps too is removed at once.
- **Policy.** `UpdateMode`: `self` fetches the channel's updates and pinned versions, `managed`
  fetches only pinned versions as IT installs the rest, `off` fetches nothing. Unset, it is
  `managed` where the launcher was installed for the whole computer (the machine-wide MSI, or the
  PKG), as IT installs the versions there, and `self` otherwise. The launcher gives that default
  to `qordia-policy`, as a desk gives its own to settings policy leaves out; it is not written into
  machine policy at install, which would make the computer look managed, and which Group Policy
  deletes when IT clears the setting. `UpdateChannel`: `stable` or `beta`, unset `stable`. For both,
  the narrowest value any level sets wins.
- **Rings (E7).** `UpdateRing`: `pilot`, unset, reads `<channel>.json` as above; `broad` reads
  `<channel>-broad.json` instead, whose `channel` is still the channel's name, so every version
  already shipped reads it too. `broad` wins over `pilot`, and a value that cannot be read counts
  as `broad`. `channels.mjs` writes the broad files from the release dates GitHub gives
  (`tools/release/offers.mjs`): the newest release on the channel that has been out for 7 days.
  Neither ring is offered a version `tools/release/withdrawn.json` lists, and broad none that
  `tools/release/held.json` lists, which holds a release back without withdrawing it. A withdrawn
  version that broad took stays until the fix reaches broad, as its computers learn of the
  withdrawal only from a newer release: moving broad early would need to know whether broad had
  taken the version before it was withdrawn, which the releases do not record. `site.yml` also runs
  each day, so that a release
  reaches broad without a push. Rings matter with `self` only: with `managed`, IT's own deployment
  rings in Intune or Configuration Manager do the same. The heartbeat names the channel and the
  ring, and the admin service counts installations by them.
- **A mirror (E7).** `UpdateMirrorUrl`, which only the computer's policy sets, names one folder,
  https, http on localhost or a file URL, that holds each release in `v<version>/`, as GitHub's
  release does, and the channels' files beside them; IT writes its own channel files there, so it
  sets its own rings and delays. The launcher fetches pins from it and the runtime its updates.
  Nothing from it is trusted: each version is verified as one from GitHub. One that cannot be read
  turns `UpdateMode` off, so that nothing is fetched from anywhere else. It replaces the debug-only
  `QORDIA_RUNTIME_MIRROR` and `QORDIA_TEST_CHANNELS` the runtime and the launcher read in M9;
  `QORDIA_RUNTIME_MIRROR` is still the CLI's. A channel's file that offers a version at or below
  the highest verified ends the check quietly, as it does after a move from pilot to broad.

### Installers

- **Windows: one MSI per version and scope**, from our own WiX 3.14.1 source (the version Tauri
  uses, checked by SHA-256), as Tauri's MSI installs for the whole machine only. Each version is its
  own product, so installing N+1 never removes N, as with .NET runtimes. The launcher and the
  `qordia://` registration are components every version's MSI shares, so the newest launcher stays
  until the last version is removed: the launcher's file version orders a version's pre-releases
  before it (`0.1.0-rc.1` is 0.1.0.30001, `0.1.0` is 0.1.0.65535), so Windows Installer replaces it
  with a newer one only. Every component's key path is a registry value under
  `Software\Qordia\Installed\<version>`, as one installed for the user alone must have. Machine-wide
  (`qordia-<v>-<arch>.msi`) installs to Program Files and registers under HKLM; per-user
  (`qordia-<v>-<arch>-user.msi`) installs to `%LOCALAPPDATA%\Programs\Qordia` and needs no
  administrator. `msiexec /i … /qn` installs silently. Neither adds a Start menu entry, as the
  launcher opens desks from links.
- **Admin settings on Windows.** `POLICYFILE=<policy.json>` writes that file's settings into
  `HKLM\Software\Policies\Qordia` at install, where machine policy already lives. The launcher does
  it for the MSI (`qordia-launcher.exe --write-policy <file>`, a deferred custom action that runs as
  the computer, last, so that nothing after it rolls the install back; both settings are secure
  properties, which an install elevated by UAC keeps), with a writer beside the registry reader in
  `qordia-adapter-policy`, from the same generated table of settings, so a setting is stored the one
  way it is read. `qordia-policy` checks the file as `qordia validate --policy` does. A file that
  policy finds an issue in, or named by a relative path, fails the install before the registry
  changes. The write is one registry transaction, so the old policy stays whole until it is done,
  and if it fails or the install ends first. There is no policy file under `%ProgramData%`, as
  users may create files there. `WEBVIEW2FOLDER=<folder>` sets
  Microsoft's `BrowserExecutableFolder` policy for `qordia-shell.exe`, which gives the runtime a
  Fixed Version WebView2 and which the admin can change later. We never use Tauri's `fixedRuntime`:
  it sets the environment variable in the process, which overrides the admin's policy.
- **macOS: a PKG** made with `pkgbuild` and `productbuild`, as Tauri makes none. The launcher goes to
  `/Applications/Qordia.app` and the runtime to its versioned folder, as a package of its own per
  version. Admins configure it with configuration profiles (E2). It waits for the macOS parity
  milestone, which has a Mac to try it on: until then a Mac gets the runtime from npm, as the CLI
  fetches it, or from a branded installer.

### Docs per version

VitePress has no versions. Each release builds the site with the base `/v/<major.minor>/` and attaches
it to the release; `site.yml` puts those builds under `/v/` with a version menu, and `/docs/` follows
`main`. This starts with the second minor version: until then `/docs/` is the only one, and there is
nothing to choose between.

## Consequences

- The launcher is updated by installing a newer release, not by itself. So its contract with the
  runtime (the folder, the program the statement names, `--from-launcher`, `up/<v>`, and the
  registration of `qordia://` as `"<folder>\qordia-launcher.exe" "%1"`, by which a runtime knows a
  launcher is installed) stays stable.
