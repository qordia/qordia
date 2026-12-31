---
layout: it
title: For IT and security
description: What leaves the computer, what you can lock, where the secrets are, and what we have not finished.
heading: Take this page to the security review.
lead: Qordia is a desktop program that runs your web apps in their own windows and passes messages between them. Here is what leaves the computer, what you can lock, where the secrets are and what we have not finished.
note: All of it was tested on Windows 11. The macOS version has not been through these checks, so read this as Windows only.
---

## What leaves the computer

Your apps talk to their own servers, as they would in a browser, and the desk loads from the
addresses in its manifest. Telemetry, audit records and crash reports stay where they are until
machine policy says where to send them. None of them come to us.

| What | Where it goes | If you set nothing |
|---|---|---|
| Sign-in | Your OpenID Connect provider, through the person's own browser | Nobody signs in |
| Layouts and app state | [Your storage service](run-a-server.md), over HTTPS | They stay on the computer |
| Audit records | Syslog, OpenTelemetry, Splunk or any HTTPS address in `AuditSinks` | They stay in a file on the computer |
| Telemetry | Your OpenTelemetry collector, in `TelemetryEndpoint` | It is off |
| Crash reports | The address in `CrashReportUrl` | They stay on the computer |
| Updates of Qordia | `qordia.app/releases/`, which names the newest version, and GitHub, which serves its files, or, from 0.1.0-rc.1, your mirror in `UpdateMirrorUrl` | Installed for the whole computer, it fetches only the versions desks pin. Installed for one user, it also updates itself |
| WebView2, Microsoft's browser engine | Microsoft, for its settings and updates: `config.edge.skype.com`, `edge.microsoft.com` and `*.dl.delivery.mp.microsoft.com` | It does this by itself, and sends Microsoft diagnostic data |

Those addresses are what WebView2 asked for in five minutes on a desk whose only page was on the
computer, in December 2026. Some of its diagnostic data is always sent, and the Windows setting for
diagnostic data decides the rest: see [Microsoft's
page](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/data-privacy). Qordia runs
it with SmartScreen off, so it does not check the pages people open with Microsoft.

From 0.1.0-rc.1, the runtime needs WebView2 120.0.2210.55 or later. On an older one it opens no
desk and says why.
[Supported platforms](platforms.md)

Qordia calls no AI model. Developers who build a desk with an AI coding tool may let it run
`qordia mcp`, on their own computer. That reads the desk's folder and the docs in the CLI's package,
and sends nothing anywhere. What the tool sends to its model is up to the tool and how you set it up.

[Audit and telemetry, in full](telemetry.md)

## What you can set

Use Group Policy, Intune or another MDM ([deploy with your tools](deploy-tools.md)). Machine policy
comes first, then user policy, the desk's manifest, and the person at the desk. Each one can tighten
what the one above it allows. None can loosen it.

| Setting | What it does |
|---|---|
| `AllowedManifestUrls` | Where desks may load from. A desk from anywhere else has to be signed |
| `RequireSignedManifest` | Every desk has to be signed, wherever it comes from |
| `AllowedModules` | Which modules may run, by name or prefix |
| `RequireModuleIntegrity` | A module has to match its hash in the manifest, unless it is one of ours |
| `BridgeEnabled` | When 0, programs outside a desk, such as Node.js services and extensions, cannot join it |
| `AgentsEnabled`, `AllowedAgents` | Whether desks may have [agents](agents.md), and which apps may be one. An agent you do not allow is left out of its desk. [Qordia's copilot](copilot.md) is the app `copilot`. This holds for [Claude Desktop and other MCP clients](mcp.md) as well, which are agents of a desk |
| `AllowedAgentEndpoints` | Which [models and MCP servers](gateway.md#for-it) agents may reach through the desk, which signs in there with keys that no app gets. Any other is left out of its desk |
| `AgentApprovals`, `AgentStandingGrants` | Agents [ask the person at the desk](agents.md#approvals) before they change something. With `read`, they ask before they read too. When the second is 0, nobody can allow the same thing for the rest of their session |
| `NativeAppsEnabled`, `AllowedNativeApps` | Whether desks may start programs on the computer as native apps, and [which](policy.md#programs-in-allowednativeapps), by path or by publisher. A desk from the network starts none that you do not list |
| `StateLocalMode` | With `memory`, a desk keeps its layouts, its state and what web pages store off the disk. What is there already stays |
| `DataProtectionCapture` | With `block`, screenshots, recordings and shared screens show the apps' windows black |
| `DataProtectionClipboard` | Where people may paste what they copy in an app: anywhere, in the same desk, in that app, or nowhere |
| `DataProtectionPrint`, `DataProtectionDownload` | Whether people can print from the apps, or save files from them |
| `OfflineGraceMinutes` | How long a desk keeps working when your sign-in provider is down, and how old the manifest may be that a signed desk opens from when its own server is |
| `CustomCAs` | More certificate authorities for what the runtime itself fetches. Web apps trust the computer's only |
| `UpdateMode`, and from 0.1.0-rc.1 `UpdateRing` and `UpdateMirrorUrl` | Whether Qordia updates itself or you install each version, how soon a computer takes one, and where it fetches them from |
| `LockedSettings` | Settings that people cannot change for themselves |

[Every setting, the ADMX template and a sample file](policy.md)

[What each block covers, and what it does not](data-protection.md)

## Where the secrets are

| Secret | Kept in | Who can read it |
|---|---|---|
| Refresh token | The runtime's memory, and Windows Credential Manager between runs | The runtime. It never reaches a web page |
| Access tokens | The runtime's memory | Each app, for the scopes its manifest entry lists |
| The key to a desk's layouts and state, which are encrypted on the disk | Windows Credential Manager | The runtime |
| Database credentials | Your storage service | The storage service. A desk never has one |

[Sign-in and tokens](security/auth.md) lists the threats we thought of and how each one is tested.

## How you know a release is ours

Each release has a statement of its files, signed with our release key. The launcher, the runtime
and the CLI check each version they fetch against it, and the launcher checks one again before it
starts it, so a mirror or a proxy cannot change a version's files. The file that names a channel's
newest version is not signed: a hostile one can hold updates back, but the runtime never takes an
update at or below the newest version it has verified on its channel. A desk's own installer, from
`qordia package --installer`, holds a copy of the runtime that its maker rebrands and signs, and
nothing checks it against our statement.

0.1.0-rc.0 and rc.1 are signed with a key kept as a CI secret, which rc.0 trusts for any version
until it is updated. From rc.2, keys kept in AWS KMS sign, and never leave it. From rc.1, GitHub
attests which workflow and commit built each file, with an SBOM of what it holds: check a download
with `gh attestation verify` or `npx @qordia/cli verify`. The MSIs are not signed with Authenticode
yet. [Releases and their keys](security/releases.md)

## What it writes down

One line for each desk, module and app that starts or is turned away, each sign-in, each call an app
had no permission to make and, after 0.1.0-rc.2, each tool an [agent](agents.md) used and each model it asked. Every line carries the hash of the one before, so
`qordia audit verify` finds a line that was changed, added or taken out.

```json
{
  "hash": "9f2c41…", "prev": "51b8e0…", "seq": 9,
  "time": "2026-12-10T10:54:15.486Z",
  "type": "permission.denied", "outcome": "failure",
  "code": "permission_denied",
  "reason": "app `orders` needs the `admin` scope in the desk's manifest",
  "app": { "id": "orders" },
  "desk": { "id": "acme-support", "name": "Acme Support" },
  "user": { "account": "ACME\\jdoe" }
}
```

That is an example, shortened and spread over lines. A record never holds a token, a document, or
what the apps said to each other.

Every file the runtime keeps is listed in [Virtual desktops](vdi.md), with which of them a profile
that is kept should keep.

## Who can use it

Qordia's own windows are made to meet WCAG 2.2 AA. The
[accessibility conformance report](accessibility-conformance.md) follows the VPAT, and says what has not
been checked yet.

## What it will not stop

Your review would find these anyway.

- Another program running as the same person. It can read their credential store and the runtime's
  memory.
- An app that holds on to its access token after sign-out. The token works until it expires.
- Two apps that the manifest gives one `session` reading each other's cookies. Every other app has
  its own, even beside one from the same address.
- Somebody with the disk reading what web pages stored there. Only the desk's own file and the pages'
  cookies are encrypted, so use BitLocker, or set `StateLocalMode` to `memory`.
- Somebody who cuts their computer off from your server opening a desk as it was when that last
  answered, or from an older manifest you signed. Today's policy still applies to it. To stop this, set
  `OfflineGraceMinutes` to 0.
- A camera pointed at the screen. `DataProtectionCapture` also misses what WebView2 draws in windows
  of its own, such as the list of a drop-down box.
- Somebody deleting the last lines of the audit file on their own computer. That leaves no trace, so
  trust the copy in your SIEM.

## If you find a hole

[Report it privately on GitHub](https://github.com/qordia/qordia/security/advisories/new). Please
don't open a public issue.
