# @qordia/cli

The `qordia` command. It makes desks and their parts, opens, checks and packages them, runs the
[storage server](../../docs/run-a-server.md) a desk installs, signs manifests, and checks the runtime's
audit files. It needs only Node.js 22 or later. `npx create-qordia my-desk` starts a desk that has it,
and [docs/cli.md](../../docs/cli.md) has every command.

```sh
npx @qordia/cli manifest keygen key.pem
npx @qordia/cli manifest sign --key key.pem --for https://desks.acme.example/trading/ qordia.json
```

`keygen` writes a new key to `key.pem` and prints the line to add to the `ManifestSigningKeys`
policy. Keep `key.pem` out of any repository. `sign` writes `qordia.json.jws`, to serve beside the
manifest. See [signed desks](../../docs/policy.md#signed-desks).

```sh
npx @qordia/cli audit verify
```

`audit verify` checks that no line of the runtime's audit files was changed, removed, added or
moved, and exits with 1 if one was. With no argument it reads this computer's audit folder; give
files or folders to check others. See [audit records](../../docs/telemetry.md#audit-records).
