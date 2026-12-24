# Run a storage service in production

This is for whoever runs the [state service](state-service.md) or the
[storage server](storage-server.md): what to do about tenants, users who leave, backups and failures.

## One deployment for each tenant

A deployment serves one tenant. It trusts the tokens of one sign-in provider (`QORDIA_ISSUER`) and
keeps everything in one database. In Entra ID, the issuer names the directory, so a user of another
one is refused. Two companies, or two parts of one that must be kept apart, each get their own
deployment, with a database, an audience and credentials of their own.

Within a deployment, documents are kept apart by desk and by user. The user comes from the token, so
nobody can name another's.

## Users who leave

The service keeps a user's documents until something deletes them. It also keeps the day each user
last used each desk, so that you can delete what nobody comes back for. Two commands of
`@qordia/storage-server` do that. They work in the database, with the same settings as the server,
here [in `storage.env`](storage-server.md#option-a-the-storage-server), and on the Rust state
service's database too, with `@qordia/storage-postgres`.

`prune` deletes the documents of users who have not used a desk for a number of days, at least 7:

```sh
node --env-file=storage.env node_modules/@qordia/storage-server/dist/main.js prune 400
```

With the [compose file](run-a-server.md#2-start-it-with-a-database), run it in the server's container:

```sh
docker compose exec storage node node_modules/@qordia/storage-server/dist/main.js prune 400
```

Run it on a schedule, such as daily, from a cron job or a Kubernetes `CronJob` with the server's
image. It goes by desk, so a user who still uses one desk keeps what they have there. For users whom
the service has not seen since it began to keep the day, the days start with the first run. So update
every server to a version that keeps it before that run: an older one does not say who was there, and
`prune` would take its users for gone.

`erase` deletes all that one user has, on every desk, for when they ask for it (GDPR, article 17).
It takes their id at the sign-in provider, the `sub` of their tokens. Take it from the service's
[audit records](telemetry.md#the-records-of-storage-services): in Entra ID, it is not the user's
object id, and each API has its own for the same user.

```sh
node --env-file=storage.env node_modules/@qordia/storage-server/dist/main.js erase 5f0c6a1e-...
```

Disable the user's account first. If a desk of theirs goes on writing, `erase` fails and says so; run it
again once the desk has stopped. What these commands do not reach:

- **The team's documents.** They are the team's, whoever published them.
- **The user's computers.** Their desks keep copies, encrypted
  ([Data protection](data-protection.md)), and what never goes to the service. If the user signs in
  again, the desk drops its copies, but sends what they changed and it had not sent. So delete their
  profile on each computer, and run `erase` again if they used a desk since.
- **Audit records.** They name the user who wrote a document, never what was in it. Keep them as long
  as your rules for audit say.
- **Backups.** Run `erase` again after you restore one.
- **Object stores.** The S3 provider leaves an empty object where a document was, whose name holds the
  document's. Add a lifecycle rule that expires objects smaller than 1 byte
  (`ObjectSizeLessThan: 1`) whose names start with `QORDIA_S3_PREFIX` and `d/`. A bucket that keeps
  old versions keeps the documents in them, so expire those too.

## Backups

Back up the database, as you do any other: the services keep nothing anywhere else. Desks keep a copy
of what each user has too, unless `state.local.mode` is `memory`.

To restore a backup, give the documents a new name before any desk sees them, so that desks send back
what users had made since. Under the old name, a desk takes what is missing for deleted, and within a
minute deletes its copy too.

1. Stop every server, and the job that runs `prune`.
2. Restore the backup.
3. Remove the old name, as below.
4. Start the servers, which make another, and the job.

| Database | What to run |
|---|---|
| Postgres | `DELETE FROM service;` |
| SQL Server | `DELETE FROM qordia_service;` |
| MongoDB | `db.qordia_service.deleteMany({})` |
| S3 | Delete the object `id` in the bucket, under `QORDIA_S3_PREFIX` |

Desks never send the team's documents back, so those stay as they were in the backup. An admin who
published since publishes again from their own copy. For `prune`, the days start again.

## Failures and more than one server

A desk works without the service: it keeps each edit and sends it when the service is back. So a short
outage costs users nothing but news of changes from their other computers, and the first start of a
desk on a computer that is new to them.

The services keep no state of their own, so run two or more behind a load balancer, with no sticky
sessions. The Helm chart runs two. A desk hears at once of a change made through the same server, and
within a minute of one made through another. To update, replace them one at a time.

The database is then what can fail. Use one that replicates and fails over on its own, such as a
managed Postgres in two zones. Replacing a document on condition needs the latest version, so point
the services at the primary, never at a read replica. After a failover that loses the last writes, as
asynchronous replication can, give the documents a new name in the same way. What desks have dropped by
then is lost.

A health check can only connect to the port, as every path needs a token. The Node server also
starts when the sign-in provider cannot be reached, and answers 503 until it can, so check a new
deployment [with a desk](run-a-server.md#5-see-that-it-works).
