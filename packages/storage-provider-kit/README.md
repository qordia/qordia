# @qordia/storage-provider-kit

For writing a storage provider: what keeps the documents of
[`@qordia/storage-server`](../storage-server/README.md) in a database that Qordia has no package for. It
has the `StorageProvider` interface, a provider in memory, and `checkProvider`, the tests that every
provider passes.

```ts
import type { CreateProvider } from '@qordia/storage-provider-kit';

const create: CreateProvider = async (env) => new MyProvider(env['MY_DATABASE_URL']);
export default create;
```

See [write a provider](../../docs/storage-server.md#write-a-provider).
