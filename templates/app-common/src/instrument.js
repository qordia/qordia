// Links this app to the others on the desk over FDC3 3.0: it shares the instrument the user picks,
// and shows the one another app shared.
import { getAgent } from '@finos/fdc3';

/** The instruments the app offers. */
export const TICKERS = ['MSFT', 'AAPL', 'NVDA'];

/**
 * Joins the desk's first user channel, calls `show` with the ticker of each instrument another app
 * shares on it, and gives a function that shares one.
 * @param {(ticker: string) => void} show
 * @returns {Promise<(ticker: string) => Promise<void>>}
 */
export async function linkInstruments(show) {
  const fdc3 = await getAgent();
  const [first] = await fdc3.getUserChannels();
  if (first !== undefined) await fdc3.joinUserChannel(first.id);
  await fdc3.addContextListener('fdc3.instrument', (instrument) => {
    show(String(instrument.id?.ticker ?? ''));
  });
  return (ticker) => fdc3.broadcast({ type: 'fdc3.instrument', id: { ticker } });
}
