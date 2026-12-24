# @qordia/storage-postgres

Keeps the documents of [`@qordia/storage-server`](../storage-server/README.md) in Postgres 13 or
later. Install it beside the server, and set:

```ini
QORDIA_STORAGE_PROVIDER=@qordia/storage-postgres
QORDIA_POSTGRES_URL=postgres://user:password@host/database?sslmode=verify-full
```

It makes its tables if they are not there. After that, its user needs only to read and write them.

See [docs/storage-server.md](../../docs/storage-server.md).
