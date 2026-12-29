# Schemas

JSON Schemas here are the single source of truth for every type that crosses a boundary (IPC,
manifest, storage, HTTP).

- `cargo xtask codegen` generates Rust types into `crates/qordia-types/src/generated/` (typify) and
  TypeScript types into `packages/protocol/src/generated/` (json-schema-to-typescript).
- Commit the generated files. `cargo xtask check codegen` fails in CI when they are stale.
- Write draft-07 schemas with a `title` on the root and on every entry in `definitions`, and a
  `description` on every property. Set `additionalProperties` explicitly.
- A schema of ours may `$ref` a definition in another, such as
  `platform-manifest.v1.json#/definitions/LocalMode`: codegen uses the other schema's type, in Rust
  and TypeScript, and does not emit a copy. The FDC3 schemas in `ipc/fdc3/` are bundled into one
  instead (see `ipc/fdc3/README.md`).
- A `title` is a type name. Keywords beside a `$ref`, such as a `description`, are kept: the field
  gets the description and the type keeps its name.
- Avoid `pattern`, `default`, `minimum`/`maximum` and `uniqueItems`. typify turns `pattern` and
  `default` into code with a global lazy regex or an `unwrap`, and does not enforce number ranges
  or uniqueness. Check those rules in the crate that owns the concept, with a fix in the message.
- Version in the file name (`error.v1.json`). A breaking change is a new file, plus a migration
  where data is stored.

| Schema | Generates | Since |
|---|---|---|
| `error.v1.json` | `PlatformError`, `ErrorCode`: the one public error model | M0 |
| `platform-manifest.v1.json` | `PlatformManifest`: a desk's branding, apps (FDC3 AppD v2 records plus `window`, `permissions`, `auth`), workspaces, modules, sign-in and state service | M1 |
| `ipc/qordia/windows.v1.json` | `WindowEvent`, `WindowInfo`: app windows and what happens to them | M3 |
| `ipc/qordia/session.v1.json` | `SessionEvent`: the user's session and when it changes | M4 |
| `ipc/qordia/user.v1.json` | `User`: the signed-in user | M4 |
| `ipc/qordia/state-event.v1.json` | `StateEvent`: the value of a state key changed | M5 |
| `ipc/qordia/workspace-event.v1.json` | `WorkspaceEvent`: the desk is being saved | M5 |
| `ipc/qordia/workspace-info.v1.json` | `WorkspaceInfo`: a saved workspace | M5 |
| `workspace.v1.json` | `WorkspaceSnapshotV1`: a saved workspace, as before W1, and the parts that version 2 has too | M5 |
| `workspace.v2.json` | `WorkspaceSnapshot`: a saved workspace, with the groups its windows are in | W1 |
| `state.v1.json` | `StateDocument`: a saved document, and what the state service answers | M5 |
| `state-api.yaml` | Nothing: the OpenAPI description of the state service's protocol | M5 |
| `policy.v1.json` | `Policy`: the machine policy IT sets. Codegen also writes every file in `policy/` from it: ADMX and ADML, a macOS configuration profile and a sample `policy.json`. Each setting has an `x-display-name`, what Group Policy shows, and a list is a `$ref` to `Strings`, so that its type tells not set from empty | E2 |
| `team.v1.json` | `TeamDefaults`: a team's values for settings, keys for commands and tokens over the theme, in a file a desk's manifest names | E5 |
| `ipc/qordia/desk-setting-changed.v1.json` | `DeskSettingChanged`, `SettingInfo`: a setting of the desk, its value for the user and where it comes from, as `list_settings` gives it | E5 |
| `ipc/qordia/shortcut-info.v1.json` | `ShortcutInfo`: a command and the key that runs it for the user, as `list_shortcuts` gives it | E5 |
| `fleet.v1.json` | `FleetReport`: what the installations of a desk run, as the admin service answers | E6 |
| `ipc/qordia/wscp.v1.json` | `WscpMessage`: the handshake on a desk's local bridge before any FDC3 message, copied from the draft FDC3 WebSocket Connection Protocol 1.0 | M7 |
| `ipc/qordia/qordia-call.v1.json` | `QordiaMessage`: Qordia's own calls and events on a desk's local bridge, beside the FDC3 messages | M7 |
| `bridge.v1.json` | `BridgeFile`: where a running desk's local bridge listens, and the secret of each of its apps of `type` `other`, in a file only the user may read | M7 |
| `runtime-release.v1.json` | `RuntimeRelease`: the signed statement of a release of the runtime, every file of it for each platform | M8 |
| `runtime-channel.v1.json` | `RuntimeChannel`: the newest release on a channel, which a runtime reads to learn of an update | M9 |
| `ipc/fdc3/` (copied from FINOS) | `qordia_types::fdc3`: the FDC3 Desktop Agent Communication Protocol messages (Rust only; TypeScript uses `@finos/fdc3-schema`) | M2 |
