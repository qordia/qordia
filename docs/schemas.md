# Schemas

Every file you write for Qordia has a JSON Schema. Name it as `$schema` and your editor completes
and checks the file as you type. Each schema is served at the address in its `$id`.

| File | What it is | Schema |
|---|---|---|
| `qordia.json` | [A desk](manifest.md) | [platform-manifest.v1.json](../schemas/platform-manifest.v1.json) |
| `qordia-module.json` | [A module](modules.md#the-manifest) | [module-manifest.v1.json](../schemas/module-manifest.v1.json) |
| `qordia-theme.json` | [A theme](theming.md) | [theme.v1.json](../schemas/theme.v1.json) |
| `qordia-strings.json` | [A string package](manifest.md#strings) | [strings.v1.json](../schemas/strings.v1.json) |
| `fr.json` and the like | One language's strings in a package | [catalog.v1.json](../schemas/catalog.v1.json) |
| The file a desk names as `team` | [A team's defaults](manifest.md#team-defaults) | [team.v1.json](../schemas/team.v1.json) |
| `/etc/qordia/policy.json` | [Machine policy](policy.md) | [policy.v1.json](../schemas/policy.v1.json) |

These describe what Qordia writes:

| What | Schema |
|---|---|
| [An audit record](telemetry.md#audit-records) | [audit-event.v1.json](../schemas/audit-event.v1.json) |
| An error, in every SDK and the storage service | [error.v1.json](../schemas/error.v1.json) |
| A saved layout | [workspace.v2.json](../schemas/workspace.v2.json), and [workspace.v1.json](../schemas/workspace.v1.json) as older versions saved it |
| A saved document, as [a storage service](storage-server.md) keeps it | [state.v1.json](../schemas/state.v1.json) |
| What the [admin service](admin-service.md#the-fleet) says runs where | [fleet.v1.json](../schemas/fleet.v1.json) |
| The theme's tokens, as pages get them | [theme-tokens.v1.json](../schemas/theme-tokens.v1.json) |

A schema's version is in its name. A change that would break a file you have written gets a new
name.
