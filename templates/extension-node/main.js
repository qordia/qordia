// The program of the extension `acme.pricer`. The desk starts it once its user signs in, with a
// secret to join the desk with once, and stops it as they sign out. It prices each instrument
// raised with the intent `GetPrice`.
import { connect } from '@qordia/node';

// A desk that refuses the program rejects this, and Node.js then ends it with exit code 1.
const desk = await connect();
// It never joins again by itself: the desk starts it again if it should run, as when the desk
// itself started again after it crashed.
desk.onConnectionChange((state) => {
  if (state === 'closed') {
    process.exit(0);
  }
});
await desk.fdc3.addIntentListener('GetPrice', (instrument) =>
  Promise.resolve({ type: 'acme.price', id: instrument.id ?? {}, value: 412 }),
);
