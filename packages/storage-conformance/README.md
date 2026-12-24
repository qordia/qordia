# @qordia/storage-conformance

Checks that a storage service, in any language, speaks the
[Qordia Storage Protocol v1](../../schemas/state-api.yaml) and keeps users apart. Give it the access
tokens of two users, in `QORDIA_TOKEN` and `QORDIA_OTHER_TOKEN`:

```sh
npx @qordia/storage-conformance --url https://storage.example.com
```

It writes documents of its own, and removes them. See
[your own service](../../docs/storage-server.md#option-b-your-own-service), which also says how to run it
without a sign-in provider.
