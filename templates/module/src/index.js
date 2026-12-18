// A module: code the desk runs in a window of its own, with the permissions its manifest asks for.
// This one shows the instrument last shared on the desk's first channel. See
// https://qordia.app/docs/modules.
import { defineModule } from '@qordia/module';

export default defineModule({
  async activate({ fdc3, window }) {
    document.body.textContent = 'Waiting for an instrument.';
    const [first] = await fdc3.getUserChannels();
    if (first !== undefined) await fdc3.joinUserChannel(first.id);
    await fdc3.addContextListener('fdc3.instrument', (instrument) => {
      document.body.textContent = `Shared: ${String(instrument.id?.ticker ?? '')}`;
    });
    await window.show();
  },
});
