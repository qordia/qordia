# Storage in your own database

Desks keep users' layouts and state with a storage service, over HTTPS, with the user's access
token. They never hold the credentials of a database or connect to one. You can run the service in
two ways (ADR 0008):

- **Option A**: `@qordia/storage-server`, on Node.js, with a provider package for your database.
- **Option B**: your own service, in any language, that passes `@qordia/storage-conformance`.

[Run your own server](run-a-server.md) sets up the first, from sign-in to a desk that uses it. This
page has every setting.

Both follow the Storage Protocol v1, [`schemas/state-api.yaml`](../schemas/state-api.yaml). The
service checks tokens and limits, and replaces a document only if it is the version the desk read.
Desks decide which edit wins. [Why the desk never holds database credentials](security/storage.md)
has the security model.

## Option A: the storage server

Put its settings in a file, `storage.env`, and keep that out of any repository:

```ini
QORDIA_STORAGE_PROVIDER=<provider package>
QORDIA_ISSUER=https://login.example.com
QORDIA_AUDIENCE=qordia.state
```

Then install and start it, in any shell:

```sh
npm install @qordia/storage-server <provider package>
node --env-file=storage.env node_modules/@qordia/storage-server/dist/main.js
```

With the settings in the environment already, `npx qordia-storage-server` starts it too.

`QORDIA_STORAGE_PROVIDER=memory` keeps documents in memory until the server stops, to try it out.

In a desk's folder, with the server and the provider installed in it,
`npx qordia storage serve --provider <provider package>` does the same, with `--listen` for
`QORDIA_LISTEN`.

| Setting | What it is |
|---|---|
| `QORDIA_STORAGE_PROVIDER` | The provider package, installed beside the server, the path of a provider module, or `memory` |
| `QORDIA_ISSUER` | The sign-in provider that the desks use, exactly as in their manifests |
| `QORDIA_AUDIENCE` | The `aud` of the access tokens for this service. Give it its own, not the desk's client id |
| `QORDIA_DESKS` | The folder of the desks' manifests, for [team layouts by role](#team-layouts-by-role). Without it, the team's documents are read-only |
| `QORDIA_JWKS_URL` | Where the issuer's keys are, if not where its discovery document says. Optional |
| `QORDIA_LISTEN` | Where to listen. `127.0.0.1:8787` unless set |
| `QORDIA_TLS_CERT`, `QORDIA_TLS_KEY` | Files of a certificate and its key, in PEM, to serve HTTPS. Read as it starts, so restart it when they are renewed. Without them, put [a proxy with HTTPS](run-a-server.md#3-put-https-in-front) in front |

Each provider package takes its own settings, such as the address of its database, from the
environment too:

| Provider | Settings |
|---|---|
| `@qordia/storage-postgres` | `QORDIA_POSTGRES_URL`, such as `postgres://user:password@host/database?sslmode=verify-full`. Postgres 13 or later. It uses the tables of the Rust service, so both can share a database |
| `@qordia/storage-sqlserver` | `QORDIA_SQLSERVER_CONNECTION`, such as `Server=host,1433;Database=qordia;User Id=qordia;Password=...;Encrypt=true`. SQL Server 2019 or later, or Azure SQL |
| `@qordia/storage-mongodb` | `QORDIA_MONGODB_URL`, such as `mongodb://user:password@host/qordia?authSource=admin`, naming the database. MongoDB 6 or later |
| `@qordia/storage-s3` | `QORDIA_S3_BUCKET`, and `QORDIA_S3_PREFIX`, a folder of at most 64 bytes such as `qordia/`, to share it. `QORDIA_S3_ENDPOINT` for a store other than AWS, such as MinIO, which needs conditional writes. The region and credentials come from the AWS SDK's own settings, such as `AWS_REGION` and a role |

Each makes its tables, or its indexes, if they are not there. After that, its user needs only to read
and write them. The S3 provider needs a bucket that is there, and leaves an empty object where it
deletes a document.

Access tokens must be JWTs, signed with RS256, PS256 or ES256. Who the user is comes from the token,
so nobody reads or changes the documents of another user.

A segment of a path can be 342 characters long, so a proxy on IIS or HTTP.sys needs
`UrlSegmentMaxLength` raised from its default of 260.

A desk uses a connection again only within a second of its last request, so a proxy or load
balancer in front must keep an idle connection open for longer than that. It must also take bodies
of 4 MiB, and pass on streams of changes as they come, as
[this configuration of nginx](run-a-server.md#3-put-https-in-front) does.

The server logs on standard error, one line for each request: the method, the path with desks and
keys as `*`, the status and the time it took. When something goes wrong in the database, desks hear
only that the service has a problem, and the log says what it was.

On standard output, the server writes its audit records (see `docs/telemetry.md`).
`createStorageServer` hands them to its `audit` option instead, if one is given; if that option
throws or rejects, the server logs it and goes on.

The server tells a desk of a change only if both are on the same replica. Desks on others see it
within a minute.

### Team layouts by role

A team's layouts are for everyone who uses the desk, or for those with one of its
[roles](manifest.md#roles). The server must know the roles itself, as it cannot trust a desk to say
who may see what. It reads them from the same manifests that the desks open: give it a folder that
has one for each desk, and its path in `QORDIA_DESKS`:

```
desks/
  trading/qordia.json
  research/qordia.json
```

It reads them once, as it starts, so restart it after a change to `auth.roles`. It does not start if
the users of one of the desks sign in elsewhere than at `QORDIA_ISSUER`.

- A user reads the layouts for everyone, and those for each of their roles. The server refuses those
  for any other role with `403`.
- Where a role and everyone have a layout of the same name, the user sees the role's. Of two roles of
  theirs, the one whose name comes first in the alphabet wins.
- Users with a role in `auth.roles.admins` change the team's layouts, for everyone or for any role of
  the desk. Nobody else may. They do it from an app or module with the `workspaces.publish` permission,
  with [`workspaces.publish`](platform.md#workspaces).

The roles come from the access token for this service, which needs the claim that `auth.roles.claim`
names, as the desk's ID token does. In Entra ID, add the groups claim to the access token of the
service's own registration, or with `"claim": "roles"`, assign its app roles there too. A user whose
token does not have the claim has no role here, whatever the desk shows them. A user moved
between groups has their new roles here with their next access token, so within its lifetime.

### In Docker or Kubernetes

Each release publishes an image, `ghcr.io/qordia/storage-server:<version>`, with the server and the
four providers above. Give it the same settings. It listens on port 8787:

```sh
docker run -p 127.0.0.1:8787:8787 --env-file storage.env ghcr.io/qordia/storage-server:0.1.0-rc.2
```

[Run your own server](run-a-server.md#2-start-it-with-a-database) has a `compose.yaml` for it with
Postgres. To build the image yourself, from the root of the repository, with dependencies at the
versions `pnpm-lock.yaml` pins:

```sh
docker build -f packages/storage-server/Dockerfile -t qordia-storage-server .
```

For a provider of your own, install it in an image made from this one:

```dockerfile
FROM ghcr.io/qordia/storage-server:0.1.0-rc.2
USER root
RUN npm install my-provider
USER node
```

Each release publishes a Helm chart too, as `oci://ghcr.io/qordia/charts/qordia-storage-server`,
which runs the image of its own version unless you set `image.repository` and `image.tag` to one you
made. It takes the provider's secret settings, such as `QORDIA_POSTGRES_URL`, from a Secret that you
make, and its [`values.yaml`](../packages/storage-server/chart/values.yaml) says what else it takes:

```sh
kubectl create secret generic qordia-storage --from-literal=QORDIA_POSTGRES_URL=postgres://...
helm install storage oci://ghcr.io/qordia/charts/qordia-storage-server --version 0.1.0-rc.2 \
  --set provider=@qordia/storage-postgres --set secret=qordia-storage \
  --set issuer=https://login.example.com --set audience=qordia.state
```

For team layouts by role, put each desk's manifest in a ConfigMap under the desk's name, and name both
in the chart's `desks`:

```sh
kubectl create configmap qordia-desks --from-file=trading=desks/trading/qordia.json
helm upgrade storage oci://ghcr.io/qordia/charts/qordia-storage-server --version 0.1.0-rc.2 --reuse-values \
  --set desks.configMap=qordia-desks --set 'desks.names={trading}'
```

The pods run as a user other than root, on a file system they cannot write. When told to stop, a
server lets the requests under way finish, for up to 10 seconds.

### In production

[Run a storage service in production](storage-operations.md) says how to delete what users leave
(`qordia-storage-server prune` and `erase`), what to do after you restore a backup, and how to run more
than one server.

## Write a provider

A provider package's default export is a `CreateProvider` of `@qordia/storage-provider-kit`. The
server imports the package and calls it with the environment when it starts.

```ts
import type { CreateProvider } from '@qordia/storage-provider-kit';

const create: CreateProvider = async (env) => new MyProvider(env['MY_DATABASE_URL']);
export default create;
```

The provider keeps JSON text by namespace and key, and replaces or deletes it only if its ETag is
the one given. A database that sorts rows by namespace and key can make its `scan` pages and
cursors with `scanFrom` and `scanPage` of the kit. Test it against your real database with
`checkProvider` of the kit, which opens it twice and throws with the name of the first check that
fails:

```ts
import { checkProvider } from '@qordia/storage-provider-kit';

test('keeps documents as the server needs', () => checkProvider(() => create(process.env)));
```

## Option B: your own service

A service of your own follows [`schemas/state-api.yaml`](../schemas/state-api.yaml), an OpenAPI 3.1
description. [`examples/storage-python`](../examples/storage-python) is one, in a file of Python,
with what a real one adds. Check yours as two users:

```sh
QORDIA_TOKEN=<a user's token> QORDIA_OTHER_TOKEN=<another user's token> \
  npx @qordia/storage-conformance --url https://storage.example.com
```

A service that says `teamRoles` in its capabilities also needs a desk that it knows, one of its roles
and two more users: one with that role, and one without it who may write the team's documents. The
first two users have no role there.

```sh
QORDIA_MEMBER_TOKEN=<their token> QORDIA_ADMIN_TOKEN=<the admin's token> \
  npx @qordia/storage-conformance --url https://storage.example.com \
  --team-desk trading --team-role trader
```

It checks documents, conditions, isolation, limits, streams of changes and roles, and removes what
it writes. Each `--bad-token` is a token the service must refuse, such as an expired one. In a
desk's folder with the package installed, `npx qordia storage test <url>` runs it too, with the same
tokens and options. In PowerShell, set each token first, as in `$env:QORDIA_TOKEN = '...'`.

Without a sign-in provider, the package's own test issuer signs the tokens. Run your service with
the settings that this prints, then press Enter:

```js
import { createInterface } from 'node:readline/promises';
import { checkService, testIssuer } from '@qordia/storage-conformance';

const audience = 'qordia.state';
const { issuer, token, badTokens, close } = await testIssuer();
const terminal = createInterface({ input: process.stdin, output: process.stdout });
await terminal.question(`QORDIA_ISSUER=${issuer} QORDIA_AUDIENCE=${audience} `);
const results = await checkService({
  url: 'http://127.0.0.1:8787',
  token: await token('alice', audience),
  otherToken: await token('bob', audience),
  badTokens: await badTokens('alice', audience),
});
for (const { name, outcome, error = '' } of results) console.log(outcome, name, error);
terminal.close();
await close();
```

`pnpm test:storage` runs it against the services of this repository, on databases in Docker, and
against the sample in Python, which needs Python 3.12 or later.
