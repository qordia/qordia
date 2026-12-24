# @qordia/storage-s3

Keeps the documents of [`@qordia/storage-server`](../storage-server/README.md) in S3, or a store
like it that has conditional writes, such as MinIO. Install it beside the server, and set:

```ini
QORDIA_STORAGE_PROVIDER=@qordia/storage-s3
QORDIA_S3_BUCKET=<a bucket that is there>
AWS_REGION=<its region>
```

`QORDIA_S3_PREFIX` is a folder in the bucket, such as `qordia/`, and `QORDIA_S3_ENDPOINT` the
address of a store other than AWS. Credentials come from the AWS SDK's own settings, such as a role.

See [docs/storage-server.md](../../docs/storage-server.md).
