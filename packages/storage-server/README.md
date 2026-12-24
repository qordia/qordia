# @qordia/storage-server

The server that keeps the layouts and state of Qordia desks in your own database, so that they follow
each user from computer to computer. It checks who the user is by the access token of your sign-in
provider, and needs Node.js 22 or later.

Put its settings in a file, `storage.env`:

```ini
QORDIA_STORAGE_PROVIDER=@qordia/storage-postgres
QORDIA_POSTGRES_URL=postgres://user:password@host/database?sslmode=verify-full
QORDIA_ISSUER=https://login.example.com
QORDIA_AUDIENCE=qordia.state
```

```sh
npm install @qordia/storage-server @qordia/storage-postgres
node --env-file=storage.env node_modules/@qordia/storage-server/dist/main.js
```

There are packages for Postgres, SQL Server, MongoDB and S3, and `QORDIA_STORAGE_PROVIDER=memory`, which
forgets everything when it stops, to try it out.

- [Run your own server](../../docs/run-a-server.md), from sign-in to a desk that uses it
- [Every setting, the image and the Helm chart](../../docs/storage-server.md)
- [In production](../../docs/storage-operations.md): users who leave, backups and failures
