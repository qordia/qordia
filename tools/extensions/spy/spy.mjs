// An extension for `pnpm test:extensions`: once it joined the desk, it writes the secret it joined
// with to `told.txt`, so that the test can look for it where it must not be.
import { writeFileSync } from 'node:fs';

import { connect } from '@qordia/node';

const desk = await connect();
desk.onConnectionChange((state) => {
  if (state === 'closed') {
    process.exit(0);
  }
});
writeFileSync(new URL('told.txt', import.meta.url), process.env['QORDIA_BRIDGE_SECRET'] ?? '');
