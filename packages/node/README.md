# @qordia/node

A Node.js program's place on a Qordia desk: standard FDC3 3.0, the desk's state and its user, over
the desk's local bridge. It needs Node.js 22 or later and nothing else.

```js
import { connect } from '@qordia/node';

const desk = await connect({ appId: 'prices' });
await desk.fdc3.broadcast({ type: 'fdc3.instrument', id: { ticker: 'MSFT' } });
```

See [docs/node.md](../../docs/node.md).
