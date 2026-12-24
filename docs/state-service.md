# The state service

The state service keeps users' layouts and state, so they follow each user from computer to computer.
A desk works without it, and then keeps them on the computer only.

This one is in Rust, and keeps them in Postgres. Any other service that follows
[`schemas/state-api.yaml`](../schemas/state-api.yaml) will do too: it replaces documents on
condition, and the desks do the rest (ADR 0007). The [storage server](storage-server.md), on
Node.js, takes other databases as well, and [Run your own server](run-a-server.md) helps you pick
one and set it up, sign-in included.

Desks send each edit within seconds, and look for those from other computers at least every minute.
Edits made offline wait on the computer.

## Run it

Each release publishes an image, `ghcr.io/qordia/state-server:<version>`. With [the settings
below](#settings) in a file, `state.env`, and a Postgres of your own:

```sh
docker run --init -p 127.0.0.1:8787:8787 --env-file state.env ghcr.io/qordia/state-server:0.1.0-rc.2
```

From a clone of the repository, this builds the service and starts it with a Postgres. Copy
`.env.example` to `.env` first, and fill it in:

```sh
docker compose --env-file .env -f services/state-server/compose.yaml up
```

Either listens on port 8787 of this computer. Desks on other computers need HTTPS, so put a reverse
proxy in front of it, such as [this one of nginx](run-a-server.md#3-put-https-in-front). A segment
of a path can be 342 characters long, so a proxy on IIS or HTTP.sys needs `UrlSegmentMaxLength`
raised from its default of 260.

A desk uses a connection again only within a second of its last request, so a proxy or load
balancer in front must keep an idle connection open for longer than that.

Without Docker, `cargo run -p qordia-state-server` runs it, with the same settings.

### Settings

They come from the environment:

| Setting | What it is |
|---|---|
| `DATABASE_URL` | The Postgres database, such as `postgres://user:password@host/database`. The service makes its tables |
| `QORDIA_ISSUER` | The sign-in provider that the desks use, exactly as in their manifests |
| `QORDIA_AUDIENCE` | The `aud` of the access tokens for this service. Give it its own, not the desk's client id |
| `QORDIA_LISTEN` | Where to listen, such as `127.0.0.1:8787`. The image sets it |
| `QORDIA_DESKS` | The folder of the desks' manifests, for [team layouts by role](storage-server.md#team-layouts-by-role). Without it, the team's documents are read-only. Optional. In the `.env` of the compose file, give its full path |

Access tokens must be JWTs, signed with RS256, PS256 or ES256. Who the user is comes from the token,
so nobody reads or changes the documents of another user.

The service logs on standard error. On standard output, it writes its audit records (see
`docs/telemetry.md`).

## In production

[Run a storage service in production](storage-operations.md) says how to delete what users leave, what
to do after you restore a backup, and how to run more than one.
