# Decision records

One file for each decision: what the problem was, what we decided, and what follows from it. A change
to the crates, to which may depend on which, or to the engineering standards needs a new one, named
`NNNN-short-title.md`.

| Record | Decision |
|---|---|
| [0001](0001-architecture.md) | Architecture, crate layout and the Power of 10 |
| [0002](0002-manifest-and-app-isolation.md) | The manifest crate, desk identity and app isolation |
| [0003](0003-fdc3-agent-and-wire-protocol.md) | The FDC3 desktop agent, its wire protocol and `window.fdc3` |
| [0004](0004-platform-sdk.md) | The platform SDK's connection, its errors and the test desk |
| [0005](0005-sign-in.md) | Sign-in and the crates behind it |
| [0006](0006-fdc3-3.md) | FDC3 3.0, and only 3.0 |
| [0007](0007-state-and-layouts.md) | Where state lives, and which edit wins |
| [0008](0008-pluggable-storage.md) | Pluggable storage |
| [0009](0009-modules.md) | Modules |
| [0010](0010-native-calls.md) | Native calls, and the dock's reserved edge |
| [0011](0011-machine-policy.md) | Machine policy, signed desks and pinned modules |
| [0012](0012-enterprise-network.md) | The enterprise network: one HTTP client, the OS's certificates and proxies |
| [0013](0013-audit-and-telemetry.md) | Audit records, telemetry and crash reports |
| [0014](0014-theming-and-customisation.md) | Themes, settings and the desk's look |
| [0015](0015-isolation-data-protection-roles.md) | Isolation, data protection and roles |
| [0016](0016-website.md) | The website, qordia.app |
| [0017](0017-recovery-and-offline-start.md) | What happens when a page, the runtime or the desk's server fails |
| [0018](0018-several-webviews-in-a-window.md) | Several webviews in one window |
| [0019](0019-local-bridge-and-extensions.md) | The local bridge, programs outside the desk and extensions |
| [0020](0020-zero-compile-cli.md) | The zero-compile CLI, the signed runtime and packaging |
| [0021](0021-releases-and-updates.md) | Releases, installers, side-by-side runtimes and updates |
| [0022](0022-release-key.md) | The release key in a key service, and how keys retire |
| [0023](0023-agents-as-apps.md) | Agents are apps, judged where every request passes |
| [0024](0024-approvals.md) | A person approves what agents change |
| [0025](0025-the-desk-as-an-mcp-server.md) | The desk as an MCP server, and who asks to come in |
| [0026](0026-agent-gateway.md) | The agent gateway: models and MCP servers without keys in pages |
| [0027](0027-agents-in-typescript.md) | Agents in TypeScript: tools for any agent loop, and none of our own |
| [0028](0028-dock-menus-and-channels-on-windows.md) | Menus in the dock, and the channel on each window |
| [0029](0029-the-reference-copilot.md) | The reference copilot, and endpoints that name their model |
| [0030](0030-tabs-and-snapped-windows.md) | Tabs and snapped windows |
| [0031](0031-native-apps.md) | Native apps: which programs a desk starts, and how |
| [0032](0032-native-apps-and-fdc3.md) | Native apps and FDC3: contexts as arguments, and programs that join again |
