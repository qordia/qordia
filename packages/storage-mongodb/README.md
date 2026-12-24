# @qordia/storage-mongodb

Keeps the documents of [`@qordia/storage-server`](../storage-server/README.md) in MongoDB 6 or
later. Install it beside the server, and set:

```ini
QORDIA_STORAGE_PROVIDER=@qordia/storage-mongodb
QORDIA_MONGODB_URL=mongodb://user:password@host/qordia?authSource=admin
```

The URL names the database. It makes its indexes if they are not there.

See [docs/storage-server.md](../../docs/storage-server.md).
