// The native app `chart` of `pnpm test:native`, which the desk starts on Node.js, and which joins it as
// any program in a language with an FDC3 library does. It answers `ViewChart` with what it heard of the
// raise, and with its process, bridge URL and secret, for the test to check. A real app never tells its
// secret. Asked to chart `DROP`, it loses its connection right after, as a program may. It ends after five
// minutes, should a test that failed have left it.
import { subscribe } from 'node:diagnostics_channel';

import { connect } from '@qordia/node';

/** @type {import('node:net').Socket | undefined} */
let socket;
subscribe('net.client.socket', (message) => {
  ({ socket } = /** @type {{ socket: import('node:net').Socket }} */ (message));
});

setTimeout(() => process.exit(), 5 * 60_000);
const desk = await connect();
let joined = 1;
desk.onConnectionChange((state) => {
  if (state === 'connected') joined += 1;
});
await desk.fdc3.addIntentListener('ViewChart', (instrument, metadata) => {
  const ticker = String(instrument.id?.['ticker']);
  if (ticker === 'DROP') setTimeout(() => socket?.destroy(), 100);
  return Promise.resolve({
    type: 'qordia.charted',
    id: { ticker },
    from: metadata.source.appId,
    timed: metadata.timestamp instanceof Date,
    pid: process.pid,
    joined,
    url: process.env['QORDIA_BRIDGE_URL'],
    secret: process.env['QORDIA_BRIDGE_SECRET'],
  });
});
