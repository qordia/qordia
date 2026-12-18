# 0021: Releases, installers, side-by-side runtimes and updates

- Status: accepted
- Date: 2026-12-18
- Milestone: M9
- Changes: the build plan's M9 tasks (no Authenticode or notarisation for the first releases, our
  own updater instead of the Tauri updater plugin, Linux only if it builds, Fixed Version WebView2
  through Microsoft's policy) and E7's updater tasks, which this decision replaces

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

- **Versions come from Changesets alone.** `@qordia/cli`, `create-qordia` and `@qordia/runtime-*`
  move together, so the CLI's version is the runtime's and names the tag `v<version>`. A
  pre-release goes `0.1.0-rc.0`, `0.1.0-rc.1` (a new changeset each time), then `0.1.0`. After
  `changeset version`, `pnpm version-packages` copies that version into the workspace's
  `Cargo.toml`, which Tauri reads as the `tauri.conf.json` files name no version, and the release
  workflow fails if it differs from the tag.
- **Builds hold no secrets.** `release.yml` builds the runtime, the launcher and the installers for
  win32-x64 (`windows-latest`), win32-arm64 (`windows-11-arm`) and darwin-universal, and, while it
  builds, linux-x64 as the runtime and its npm package alone; with `SHA256SUMS` and CycloneDX SBOMs
  (`pnpm sbom`, `cargo-cyclonedx`). A run started by hand builds everything and publishes nothing.
- **One approved job signs and publishes.** It runs in the GitHub environment `release`, which holds
  `QORDIA_RELEASE_KEY` and needs a maintainer's approval. It installs no dependencies: it checks the
  builds' files against their sums, then writes the release statement and signs it with the CLI's
  own `runtimeStatement` and `signRuntime`, which `tools/release/pack.mjs` uses for tests, bundled
  by a build job so that they need only `node:crypto`. Then, in this order, it creates the GitHub
  release as a draft with every asset, publishes the `@qordia/runtime-*` packages, publishes the
  release, and publishes the other packages, the CLI and `create-qordia` last. So no CLI is on npm
  before the runtime it fetches. Each step skips what is already done, so a failed run is run
  again. npm packages carry provenance; a pre-release goes to the `next` tag. After it, a job
  pushes the service images and the Helm chart to GHCR.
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
  holds no cryptography. The use cases are in `qordia-runtime::releases`, over the `Fetch` port.
  `qordia-adapter-releases` keeps the folders and starts programs. The launcher's trusted keys are
  `packages/cli/runtime-keys.json`, built in; only a debug build takes a test key.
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
  runtime's kept copy of its manifest (ADR 0017), so it fetches nothing the runtime fetches again;
  only a desk's first start fetches the manifest twice. A pin changed on the server takes effect at
  the desk's next start; until then the runtime that opens it warns, as below.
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
  manifest path, so the runtime still asks the user before it opens a desk from a link; it adds
  `--from-launcher`. On Windows one program registers `qordia://`: the launcher where one is
  installed, else the runtime, as today. On macOS each `Qordia.app` declares it too, as a
  developer with only the CLI signs in through it; there a runtime started by a link without
  `--from-launcher` hands the link to an installed launcher. The launcher's bundle id is
  `app.qordia.launcher`; it reads the runtime's policy domain.
- **What the launcher remembers** is one small file per fact under `facts/` in the user's folder:
  `verified/<v>`, `bad/<v>`, `up/<v>` and `checked/<channel>`, each holding when it was last
  recorded. Its name is the fact, so one whose time cannot be read still counts. Two launchers and
  the updaters of two runtimes add facts at once, and none overwrites another's. Each kind keeps
  its 257 highest versions, one more than the launcher counts, so every version below the 256
  highest marked bad still counts as bad. A copy is written beside its folder and moved into place
  whole, and moved aside before it is removed, so none is ever half there. A folder of copies that
  cannot be read, or holds over 1024 entries, is passed over; a folder of facts that cannot be
  read is an error, as a version marked bad must never run. The runtime adds `up/<v>` when its
  desk is up, which is also when E9's watcher starts watching it. The launcher waits a bounded
  time after a start; a crash before `up`, of a version never up on this computer, marks it bad and
  starts the one before it, if another kept version passes its check and may run. A version that
  ran here is not a bad update, so one crash does not remove it for good, and a desk with no other
  version is not locked out. An error the runtime reports, such as a bad manifest or a policy
  refusal, is not a crash. A copy that is not whole or fails its check is removed from the user's
  folder and passed over where an installer keeps it; one that cannot be read now, such as a file
  another program has open, is passed over. What cannot be removed or recorded is a warning, never
  a reason a desk does not open.

### Updates

- **Not the Tauri updater plugin.** It could make its requests through `Network`, but it installs
  in place: it runs the new installer or replaces the `.app`, which removes the version a desk pins,
  and it brings a second key in another format. An update is the release the CLI verifies, installed
  beside the others.
- **When.** Only a runtime the launcher started, with `UpdateMode` `self`. A minute after it starts,
  then every 6 hours, unless the fact `checked/<channel>` says another runtime of the same user
  checked within 6 hours, it reads `https://qordia.app/releases/<channel>.json`
  (`schemas/runtime-channel.v1.json`). Its readers, like a statement's, ignore a field they do not
  know, as every version ever shipped reads them. A version not above the highest verified on the
  channel ends the check there. A newer one is fetched and verified through `Network` and installed
  beside the others, and the runtime records `update.applied` or `update.rejected`. The next start
  uses it; a running desk is not touched. `site.yml` writes the channel files from the published
  releases: `stable` takes no pre-release, and `beta` the newer of the newest pre-release and the
  newest stable.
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

### Installers

- **Windows: one MSI per version and scope**, from our own WiX 3.14.1 source (the version Tauri
  uses, checked by SHA-256), as Tauri's MSI installs for the whole machine only. Each version is its
  own product, so installing N+1 never removes N, as with .NET runtimes. The launcher and the
  `qordia://` registration are components every version's MSI shares, so the newest launcher stays
  until the last version is removed. Machine-wide (`qordia-<v>-<arch>.msi`) installs to Program Files
  and registers under HKLM; per-user (`qordia-<v>-<arch>-user.msi`) installs to
  `%LOCALAPPDATA%\Programs\Qordia` and needs no administrator. `msiexec /i … /qn` installs silently.
- **Admin settings on Windows.** `POLICYFILE=<policy.json>` writes that file's settings into
  `HKLM\Software\Policies\Qordia` at install, where machine policy already lives. The launcher does
  it for the MSI, with a writer beside the registry reader in `qordia-adapter-policy`, from the same
  generated table of settings, so a setting is stored the one way it is read. There is no policy
  file under `%ProgramData%`, as users may create files there. `WEBVIEW2FOLDER=<folder>` sets
  Microsoft's `BrowserExecutableFolder` policy for `qordia-shell.exe`, which gives the runtime a
  Fixed Version WebView2 and which the admin can change later. We never use Tauri's `fixedRuntime`:
  it sets the environment variable in the process, which overrides the admin's policy.
- **macOS: a PKG** made with `pkgbuild` and `productbuild`, as Tauri makes none. The launcher goes to
  `/Applications/Qordia.app` and the runtime to its versioned folder, as a package of its own per
  version. Admins configure it with configuration profiles (E2).

### Docs per version

VitePress has no versions. Each release builds the site with the base `/v/<major.minor>/` and attaches
it to the release; `site.yml` puts those builds under `/v/` with a version menu, and `/docs/` follows
`main`.

## Consequences

- The launcher is updated by installing a newer release, not by itself. So its contract with the
  runtime (the folder, the program the statement names, `--from-launcher`, `up/<v>`) stays stable.
