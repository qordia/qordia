// The program of the app `quotes` on the headless desk of `pnpm test:bridge`, run from the folder
// where npm installed `@qordia/node`. Once the desk's extension listens, it gets a price from the
// extension and from the program of the app `prices`, and is refused a window. Then it says each
// instrument it hears on the first user channel.
import { setTimeout as sleep } from 'node:timers/promises';

import { connect } from '@qordia/node';

const { fdc3 } = await connect({ appId: 'quotes', timeout: 60_000 });
const pricer = { appId: 'acme.pricer' };
// It joins the desk a moment before it listens.
const listens = async () => {
  const { apps } = await fdc3.findIntent('GetPrice');
  return apps.some((app) => app.appId === pricer.appId);
};
for (let tries = 0; !(await listens()); tries += 1) {
  if (tries === 120) {
    throw new Error('the extension did not listen for GetPrice');
  }
  await sleep(250);
}
const msft = { type: 'fdc3.instrument', id: { ticker: 'MSFT' } };
for (const app of [{ appId: 'prices' }, pricer]) {
  const resolution = await fdc3.raiseIntent('GetPrice', msft, app);
  console.log(`${app.appId}: ${JSON.stringify(await resolution.getResult())}`);
}
try {
  await fdc3.open({ appId: 'chart' });
  console.log('chart opened');
} catch (error) {
  console.log(`chart refused: ${error instanceof Error ? error.message : String(error)}`);
}
await fdc3.joinUserChannel('fdc3.channel.1');
await fdc3.addContextListener('fdc3.instrument', (instrument) => {
  console.log(`heard ${String(instrument.id?.['ticker'])}`);
});
console.log('ready');
