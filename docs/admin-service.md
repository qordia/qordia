# The admin service

The admin service is for the people who run a company's desks. It does three things:

- It serves the desks that IT signed: each `qordia.json`, its signature and the files it names.
- It gives each desk's apps as an FDC3 App Directory, to any program that reads one.
- It counts the installations that run each desk, by version.

It is optional. A web server can serve a signed desk too, and a desk never asks the admin service who
may do what: that is in its signed manifest. Users' documents and the team's layouts belong to the
[state service](state-service.md).

## Run it

Each release publishes an image, `ghcr.io/qordia/admin-server:<version>`. Put its settings in a
file, `admin.env`:

```ini
QORDIA_DESKS=/desks
QORDIA_SIGNING_KEYS=/signing-keys
QORDIA_PUBLIC_URL=https://desks.acme.example
QORDIA_ISSUER=https://login.acme.example
QORDIA_AUDIENCE=qordia-admin
```

Then run it beside the folder of the desks and the file of the keys. It listens on port 8787, so
give it another port of the computer than a storage service has, here 8788:

```sh
docker run --init -p 127.0.0.1:8788:8787 -v ./desks:/desks:ro -v ./signing-keys:/signing-keys:ro --env-file admin.env ghcr.io/qordia/admin-server:0.1.0-rc.2
```

Desks on other computers need HTTPS, so put a reverse proxy in front of it. From a clone of the
repository, `cargo run -p qordia-admin-server` runs it without Docker. These are all its settings:

| Setting | What it is |
|---|---|
| `QORDIA_DESKS` | The folder of the desks, with a folder for each |
| `QORDIA_SIGNING_KEYS` | A file with the public keys that sign them, one a line, as `qordia manifest keygen` prints them |
| `QORDIA_PUBLIC_URL` | Where desks reach the service, such as `https://desks.acme.example` |
| `QORDIA_ISSUER` | The sign-in provider of its users, exactly as in the desks' manifests |
| `QORDIA_AUDIENCE` | The `aud` of the access tokens for this service. Give it its own, not the desk's client id |
| `QORDIA_LISTEN` | Where to listen, such as `127.0.0.1:8787`. The image sets it |
| `QORDIA_INGEST_TOKEN` | The token that desks send their heartbeats with. Without it, the service keeps no fleet |
| `DATABASE_URL` | The Postgres database for the fleet, such as `postgres://user:password@host/database`. It may be the state service's |

## Desks

A desk is a folder in `QORDIA_DESKS`, with what its manifest names by a relative path:

```text
desks/
  trading/
    qordia.json
    qordia.json.jws
    modules/acme-dock-1.2.0.tgz
    team.json
```

Sign each manifest for where the service has it (see [machine policy](policy.md)), and users open
`https://desks.acme.example/desks/trading/qordia.json`:

```sh
npx @qordia/cli manifest sign --key key.pem --for https://desks.acme.example/desks/trading/ \
  trading/qordia.json
```

The service reads a desk again for each request, so a new manifest needs no restart. It answers 503
for every path of a desk whose signature is missing or wrong, and says why in its log. Keep the
private key away from the service: it only needs the public ones.

**What is in the folder is public to everyone who reaches the service.** A desk is read before anyone
signs in, so put no secret there. Files and folders whose names start with a dot are not served, nor,
on Windows, those with a `~` in their names, nor what a link in the folder leads to outside it.

## The app directory

`GET /desks/<desk>/v2/apps` and `GET /desks/<desk>/v2/apps/<appId>` answer as the FDC3 App Directory
API does, from the desk's manifest. Without a token, they have the apps for everyone. With an access
token of `QORDIA_ISSUER` for `QORDIA_AUDIENCE`, they also have the apps for the user's roles, by the
claim that the desk's `auth.roles` names (see [the manifest](manifest.md)). An app that the user may
not have is answered as one that is not there.

Qordia's own desks do not read the directory. Their apps come from the signed manifest, so that
nobody can add one on the way.

## The fleet

With `QORDIA_INGEST_TOKEN` and `DATABASE_URL`, the service takes the [heartbeat](telemetry.md) that
runtimes send. Set `TelemetryMode` to `heartbeat` and `TelemetryEndpoint` to the service's URL in
[machine policy](policy.md), and keep the token on each computer as for any other collector. If your
telemetry goes to a collector already, have that one pass its metrics on to
`https://desks.acme.example/v1/metrics`, as OTLP in protobuf, plain or with gzip. It takes at most
16 MiB at once. The service keeps the heartbeats (`qordia.heartbeat`) and nothing else, so the
collector need not send it more.

`GET /desks/<desk>/v1/fleet` tells an admin of the desk, by `auth.roles.admins`, what its
installations run:

```json
{
  "desk": "trading.https.desks.acme.example-3a443",
  "groups": [
    {
      "version": "0.4.0",
      "webview": "143.0.3650.75",
      "os": "Windows 11 (10.0.26300) (Workstation)",
      "channel": "stable",
      "ring": "broad",
      "installations": 212,
      "running": 187
    }
  ]
}
```

`channel` and `ring` are the [channel and ring](deploy.md#update-rings) it updates in, which
runtimes before 0.1.0-rc.1 do not send. There is no `ring` where Qordia does not update itself, as
with `UpdateMode` `managed`. An installation counts for 30 days after its last heartbeat, and
counts as running for 30 minutes.
Then the service forgets it. It knows an installation by a random id, not by its user or computer.
