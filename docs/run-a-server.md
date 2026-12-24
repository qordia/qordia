# Run your own server

A desk works without a server, and then keeps [layouts and state](save-state.md) on the computer.
Run one so they follow each user from computer to computer, and so that a team can share layouts.
This page takes one from nothing to a desk that uses it.

## Which server

| Server | What it is for | You need it when |
|---|---|---|
| [Storage server](storage-server.md), on Node.js | Keeps users' layouts and state in your Postgres, SQL Server, MongoDB or S3 | Users have more than one computer, or a team shares layouts |
| [State service](state-service.md), in Rust | The same, in Postgres only | You would rather not run Node.js |
| [Admin service](admin-service.md) | Serves the desks you signed, and counts which versions run | You have many desks or computers to look after |
| Any web server | Serves `qordia.json` and the apps, as [`qordia package`](cli.md) writes them | Users open the desk from an address |

Start with the storage server, which the rest of this page is about. It and the state service speak
the same protocol and share the same tables in Postgres, so you can change your mind.

## Try it on one computer

The service knows its users by their sign-in, so even a trial needs a sign-in provider. This one,
from Qordia's own tests, lets any name in with any password, so never let anyone else reach it. Save
[`provider.mjs`](https://raw.githubusercontent.com/qordia/qordia/main/tools/sign-in/provider.mjs) in
an empty folder, and there:

```sh
npm init -y
npm install oidc-provider @qordia/storage-server
node provider.mjs
```

Beside it, write the server's settings to `storage.env`:

```ini
QORDIA_STORAGE_PROVIDER=memory
QORDIA_ISSUER=http://localhost:47801
QORDIA_AUDIENCE=state
```

In a second terminal, start the server, which with `memory` forgets everything when it stops:

```sh
node --env-file=storage.env node_modules/@qordia/storage-server/dist/main.js
```

Then add both to the `qordia.json` of a desk, and start the desk:

```json
"auth": {
  "issuer": "http://localhost:47801",
  "clientId": "desk",
  "scopes": ["profile", "state"]
},
"state": {
  "remote": { "url": "http://localhost:8787", "scopes": ["state"] }
}
```

Sign in, and the server writes a line for each request, such as `GET /v1/capabilities 200 27ms`.

## 1. Register the server with your sign-in provider

The desk sends the server an access token of the user, and the server checks who issued it
(`QORDIA_ISSUER`) and for whom (`QORDIA_AUDIENCE`). So the server needs a registration of its own,
beside [the desk's](manifest.md#sign-in), with a scope for the desk to ask for. The desk's `auth.issuer`
is the same as `QORDIA_ISSUER`, letter for letter.

### Entra ID

1. Make a registration for the server.
2. Under **Expose an API**, take the suggested application id URI, `api://<client id>`, and add a scope,
   `documents`.
3. In its **Manifest**, set `"requestedAccessTokenVersion": 2` in `api`. Without that, Entra ID issues
   tokens of version 1, which have another issuer, and the server refuses each one with 401.
4. Add the scope to the desk's registration, under **API permissions**.

```ini
QORDIA_ISSUER=https://login.microsoftonline.com/<tenant id>/v2.0
QORDIA_AUDIENCE=<the client id of the server's registration>
```

The scope is `api://<the server's client id>/documents`.

### Okta

Use a custom authorization server: Okta's own one, at `https://<domain>`, makes no tokens for your
APIs. Give it an audience, a scope, and an access policy with a rule that lets the desk's client use
that scope.

```ini
QORDIA_ISSUER=https://<domain>/oauth2/<authorization server id>
QORDIA_AUDIENCE=<the audience you gave it>
```

### Keycloak

Add a client scope to the desk's client, with an audience mapper that puts an audience of your own in
the access token. The scope is the client scope's name.

```ini
QORDIA_ISSUER=https://<host>/realms/<realm>
QORDIA_AUDIENCE=<the audience the mapper adds>
```

### Any other

The desk asks for tokens by scope alone. A provider that wants an `audience` or `resource` parameter
too needs a default for it. These steps come from the providers' own docs, and our tests use a
provider of their own, so [tell us](https://github.com/qordia/qordia/issues) if one is out of date.

## 2. Start it with a database

With Docker, save this as `compose.yaml`:

```yaml
services:
  storage:
    image: ghcr.io/qordia/storage-server:0.1.0-rc.2
    init: true
    restart: unless-stopped
    ports: ['127.0.0.1:8787:8787']
    environment:
      QORDIA_STORAGE_PROVIDER: '@qordia/storage-postgres'
      QORDIA_POSTGRES_URL: postgres://postgres:${POSTGRES_PASSWORD:?}@database/postgres
      QORDIA_ISSUER: ${QORDIA_ISSUER:?}
      QORDIA_AUDIENCE: ${QORDIA_AUDIENCE:?}
    depends_on:
      database: { condition: service_healthy }

  database:
    image: postgres:18-alpine
    restart: unless-stopped
    environment:
      POSTGRES_PASSWORD: ${POSTGRES_PASSWORD:?}
    volumes: ['documents:/var/lib/postgresql']
    healthcheck:
      test: pg_isready -U postgres -h 127.0.0.1
      interval: 2s
      retries: 30

volumes:
  documents:
```

Put its settings beside it, in `.env`, and keep that file out of any repository. The password goes
into a URL, so use letters and digits only:

```ini
POSTGRES_PASSWORD=<a long random password>
QORDIA_ISSUER=<from step 1>
QORDIA_AUDIENCE=<from step 1>
```

`docker compose up -d` starts both. The server makes its tables, and listens on port 8787 of this
computer only. For a database you have already, or another kind, see
[every setting](storage-server.md#option-a-the-storage-server). For a cluster, use the
[Helm chart](storage-server.md#in-docker-or-kubernetes).

### Without Docker

Install the server and the package of your database, with Node.js 22 or later:

```sh
npm install @qordia/storage-server @qordia/storage-postgres
```

Its settings go in an environment file, `storage.env`, as in the trial above, with
`QORDIA_STORAGE_PROVIDER=@qordia/storage-postgres` and `QORDIA_POSTGRES_URL`. On Linux, systemd can
keep it running. This is for an install in `/opt/qordia`, run by a user `qordia`:

```ini
[Unit]
Description=Qordia storage server
After=network-online.target
Wants=network-online.target

[Service]
User=qordia
WorkingDirectory=/opt/qordia
EnvironmentFile=/etc/qordia/storage.env
ExecStart=/usr/bin/node node_modules/@qordia/storage-server/dist/main.js
Restart=on-failure
# Without a pause, systemd gives up before a database that is starting is ready.
RestartSec=5
NoNewPrivileges=true
ProtectSystem=strict

[Install]
WantedBy=multi-user.target
```

Windows does not run a Node.js program as a service by itself. Use a container there, or a service
wrapper that you trust.

## 3. Put HTTPS in front

Desks on other computers reach the server over HTTPS only. It can
[serve that itself](storage-server.md#option-a-the-storage-server), or a proxy can. nginx needs two
settings changed, or it refuses documents over 1 MB and holds back news of changes:

```nginx
server {
    listen 443 ssl;
    server_name state.acme.example;
    ssl_certificate     /etc/nginx/tls/tls.crt;
    ssl_certificate_key /etc/nginx/tls/tls.key;

    # A document is at most 4 MiB.
    client_max_body_size 5m;

    location / {
        proxy_pass http://127.0.0.1:8787;
        proxy_http_version 1.1;
        proxy_set_header Connection "";
        # Desks hear of changes on a response that stays open.
        proxy_buffering off;
    }
}
```

Any other proxy needs the same: bodies of 4 MiB, responses passed on as they come, path segments of
342 characters, and connections kept open for more than a second between requests. A health check
has to be a TCP one, as every path needs a token.

## 4. Point the desk at it

Add the server and its scope to `qordia.json`. The scope is in `auth.scopes` too, so that users sign
in for it, and in no app's `auth.scopes`, so that no app can use the server itself:

```json
"auth": {
  "issuer": "https://login.microsoftonline.com/<tenant id>/v2.0",
  "clientId": "<the desk's client id>",
  "scopes": ["profile", "api://<the server's client id>/documents"]
},
"state": {
  "remote": {
    "url": "https://state.acme.example",
    "scopes": ["api://<the server's client id>/documents"]
  }
}
```

`npx qordia validate` checks it. [Layouts and state](manifest.md#layouts-and-state) has the other
fields.

## 5. See that it works

Without a token, the server answers 401, which shows that it is up and can be reached:

```sh
curl -i https://state.acme.example/v1/capabilities
```

Then open the desk and sign in. The server's log has `GET /v1/capabilities 200`. Save a layout, open
the desk on another computer as the same user, and the layout is there.

## When it does not work

A desk goes on without the server, so look in the server's log, and in
[the desk's](telemetry.md#the-log) for `cannot sync with a state service`.

| What you see | What to look at |
|---|---|
| The server does not start | The last line of its log names the setting that is missing or wrong, or says why it cannot reach the database |
| 401 for a user who is signed in | The token's issuer or audience is not the server's. In Entra ID, look at `requestedAccessTokenVersion`, and give the audience as the client id, without `api://` |
| 503, and `no keys from the sign-in provider` in the log | The server cannot reach `QORDIA_ISSUER`, or its address is wrong. The server starts without checking it. See the next section |
| 413 | A proxy in front takes smaller bodies than 4 MiB |
| Changes take up to a minute to reach another computer | A proxy holds back the stream of changes, or the two computers reach different replicas |
| Publishing to the team fails with `permission_denied` | The user has no role in `auth.roles.admins`, or the server does not have the desk's manifest: see [team layouts by role](storage-server.md#team-layouts-by-role) |

### Behind a company proxy

The server fetches the sign-in provider's keys. On Node.js, it uses a proxy only when told to, with
`NODE_USE_ENV_PROXY=1` beside `HTTPS_PROXY`. That needs Node.js 22.21, 24.5 or later. For a provider
whose certificate comes from a CA of your own, put the CA's certificate in a PEM file, and its path
in `NODE_EXTRA_CA_CERTS`. Node.js ignores the two that start with `NODE_` in a file that
`--env-file` names, so set them in the shell, in systemd's `EnvironmentFile`, or in the container's
`environment`. The Rust services follow `HTTPS_PROXY` as it is, and trust the CAs that the computer
or the image does.

## Next

- [Run a storage service in production](storage-operations.md): users who leave, backups, updates and
  more than one server.
- [Why the desk never holds database credentials](security/storage.md), for the security review.
- [`AllowedStateServices`](policy.md) in machine policy says which servers desks may use.
- [A service of your own](storage-server.md#option-b-your-own-service), in any language.
