// The program of the app `prices` in `pnpm test:bridge`, run from a folder where npm installed
// `@qordia/node`. It joins the desk, handles `GetPrice`, is refused state that its app may not use,
// and broadcasts an instrument for each line it reads.
import { createInterface } from 'node:readline';

import { connect } from '@qordia/node';

const desk = await connect({ appId: 'prices', timeout: 60_000 });
desk.onConnectionChange((state) => {
  console.log(`connection ${state}`);
});
await desk.fdc3.addIntentListener('GetPrice', (instrument) =>
  Promise.resolve({ type: 'qordia.price', id: instrument.id ?? {}, value: 412 }),
);
await desk.fdc3.joinUserChannel('fdc3.channel.1');
try {
  await desk.state.set('limit', 1, { scope: 'user' });
  console.log('state allowed');
} catch (error) {
  const { name, code } = /** @type {{ name?: unknown, code?: unknown }} */ (error);
  console.log(`state refused: ${String(name)} ${String(code)}`);
}
console.log('ready');
for await (const ticker of createInterface({ input: process.stdin })) {
  await desk.fdc3.broadcast({ type: 'fdc3.instrument', id: { ticker } });
}
await desk.close();
