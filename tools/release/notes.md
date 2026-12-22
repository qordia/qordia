## Which file do I need?

**Building a desk or an app?** You need none of these files. Run `npx create-qordia my-desk` with
Node.js 22 or later: the CLI fetches the runtime and checks it.

| You want to | Download |
| --- | --- |
| Install Qordia for every user of a Windows computer, as an administrator | `qordia-<version>-x64.msi`, or `qordia-<version>-arm64.msi` on an Arm computer |
| Install it for yourself alone, with no administrator | `qordia-<version>-x64-user.msi`, or `qordia-<version>-arm64-user.msi` on an Arm computer |
| Set Qordia's policy with Group Policy, Intune, Configuration Manager or Jamf | `qordia-policy-<version>.zip` |
| Check that a file is ours | `SHA256SUMS` and `attestations.jsonl` |

The rest are for the CLI, the launcher and security scanners. There is no installer for macOS yet.
[Which file to download](https://qordia.app/docs/downloads) says what each file is.
