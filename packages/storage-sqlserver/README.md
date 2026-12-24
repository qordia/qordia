# @qordia/storage-sqlserver

Keeps the documents of [`@qordia/storage-server`](../storage-server/README.md) in SQL Server 2019 or
later, or Azure SQL. Install it beside the server, and set:

```ini
QORDIA_STORAGE_PROVIDER=@qordia/storage-sqlserver
QORDIA_SQLSERVER_CONNECTION=Server=host,1433;Database=qordia;User Id=qordia;Password=...;Encrypt=true
```

It makes its tables if they are not there. After that, its user needs only to read and write them.

See [docs/storage-server.md](../../docs/storage-server.md).
