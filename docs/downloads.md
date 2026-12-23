# Which file to download

Each [release](https://github.com/qordia/qordia/releases) on GitHub has about fifteen files. Most
people need none of them, and nobody needs them all.

## Start here

| You want to | Download |
|---|---|
| Build a desk or an app | Nothing. Run `npx create-qordia my-desk` with Node.js 22 or later: the CLI fetches the runtime and checks it. See [build and run a desk](start.md). |
| Install Qordia for every user of a Windows computer, as an administrator | `qordia-<version>-x64.msi`, or `qordia-<version>-arm64.msi` on an Arm computer. See [install Qordia](deploy.md). |
| Install it for yourself alone, with no administrator | `qordia-<version>-x64-user.msi`, or `qordia-<version>-arm64-user.msi` on an Arm computer |
| Set Qordia's policy with Group Policy, Intune, Configuration Manager or Jamf | `qordia-policy-<version>.zip`. See [deploy with your tools](deploy-tools.md). |
| Check that a file is ours | `SHA256SUMS` and `attestations.jsonl`. See [check a file](#check-a-file). |
| Use Qordia on a Mac | Nothing yet. Install the desk's own installer from whoever runs the desk, or open it with the [CLI](cli.md). |
| Have your computers fetch Qordia from your own server | The `qordia-runtime-*` files. See [a mirror](deploy.md#a-mirror). |

To tell whether a Windows computer is x64 or Arm, open **Settings > System > About**: its
**System type** says `x64-based processor` or `ARM-based processor`.

The MSIs are not signed with Authenticode yet. So when you open one that you downloaded in a
browser, Windows says "Windows protected your PC". [Check the file](#check-a-file), then choose
**More info** and **Run anyway**. An MSI that IT deploys with Intune, Configuration Manager or
Group Policy shows no such warning.

## Every file

| File | What it is |
|---|---|
| `qordia-<version>-<arch>.msi` | The launcher and the runtime, for every user of a Windows computer. See [the MSIs](deploy.md#the-msis). |
| `qordia-<version>-<arch>-user.msi` | The same, for the user who opens it alone |
| `qordia-policy-<version>.zip` | The templates of the version's [machine policy](policy.md). See [what to download](deploy-tools.md#what-to-download). |
| `qordia-runtime-<platform>-<version>.tgz` | The runtime for `win32-x64`, `win32-arm64`, `darwin-universal` or `linux-x64`, which the CLI and the launcher fetch. You do not open it yourself. |
| `qordia-runtime-<version>.json` and `.json.jws` | The release's statement of the runtime's files, and its signature, which the CLI and the launcher check. See [what is signed](security/releases.md#what-is-signed). |
| `SHA256SUMS` | The SHA-256 hash of every other file |
| `attestations.jsonl` | GitHub's signed record of how each file was built. See [what is attested](security/releases.md#what-is-attested). |
| `qordia-sboms-<version>.tar.gz` | The SBOMs, which say what each file holds, for security scanners. See [what is attested](security/releases.md#what-is-attested). Releases up to `0.1.0-rc.2` have them as separate `*.cdx.json` files. |
| Source code (zip and tar.gz) | GitHub adds these to every release: the repository at the release's tag. Nothing installs from them, and neither `SHA256SUMS` nor the attestations cover them. |

## Check a file

A hash shows that a file is the one on the release page. On Windows, compare what `Get-FileHash`
prints with the file's line in `SHA256SUMS`, which has the same hash in small letters:

```powershell
Get-FileHash qordia-0.1.0-x64.msi
```

An attestation shows more: that Qordia's Release workflow built the file from the release's tag, on
GitHub's own computers. Check it with Node.js alone:

```sh
npx @qordia/cli verify qordia-0.1.0-x64.msi --source-ref refs/tags/v0.1.0
```

[Checking a download](security/releases.md#checking-a-download) says how to check with the GitHub
CLI, or on a computer that cannot reach GitHub.
