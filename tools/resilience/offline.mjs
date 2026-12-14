// The second part of `pnpm test:resilience`: a signed desk opens in the real runtime though its server
// is down, from the copy the runtime kept of its manifest, and its audit file says so. It uses the
// runtime the first part built. Windows only for now. See docs/resilience.md.
import { equal, ok } from 'node:assert/strict';
import { mkdirSync, readFileSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { join } from 'node:path';

import { auditRecords } from '../runtime/audit.mjs';
import { openApp, page } from '../runtime/devtools.mjs';
import { KEPT, drive, forget, testApp, testPolicy, writeDesk } from '../runtime/launch.mjs';
import { listen, qordia } from '../runtime/programs.mjs';
import { scan } from '../state/scan.mjs';

/** @typedef {{ desk: { id: string }, manifest: { url: string, signedBy?: string, keptAt?: string } }} Loaded */

const DIR = 'target/offline';
const ID = 'offline-test';
const APP = 'blotter';

rmSync(DIR, { recursive: true, force: true });
mkdirSync(DIR, { recursive: true });
// The app's server stays up.
const [desks, apps] = [serve(), serve()];
const place = `http://127.0.0.1:${String(await listen(desks))}/`;
const appUrl = `http://127.0.0.1:${String(await listen(apps))}/${APP}/index.html`;
const app = { ...testApp(APP), details: { url: appUrl } };
const manifest = {
  platform: { id: ID, name: 'Offline test', startWorkspace: 'one' },
  apps: [app],
  workspaces: [{ id: 'one', title: 'One', apps: [{ appId: APP }] }],
};
const file = writeDesk(DIR, manifest);
const desk = { url: `${place}qordia.json`, file };
const policy = testPolicy(DIR, 'signed', {
  RequireSignedManifest: true,
  ManifestSigningKeys: [sign()],
});
/** What the runtime named its files for the desk, once it has run. */
let named = '';
try {
  const online = await opens();
  equal(online.keptAt, undefined);
  desks.close();
  desks.closeAllConnections();
  const offline = await opens();
  ok(offline.keptAt !== undefined, 'the record says when the server last gave the manifest');
  equal(offline.signedBy, online.signedBy);
  equal(offline.url, online.url);
  console.log('Offline: a signed desk opened without its server.');
} finally {
  desks.close();
  apps.close();
  if (named !== '') forget(named);
  for (const copy of scan([join(KEPT, 'manifests')], {}).where(place)) rmSync(copy);
}

/** A server of the files of the desk. */
function serve() {
  return createServer((request, response) => {
    try {
      response.end(readFileSync(join(DIR, new URL(request.url ?? '', 'http://desk').pathname)));
    } catch {
      response.writeHead(404).end();
    }
  });
}

/** Signs the desk with a new key, and returns the key's entry for policy. */
function sign() {
  const key = `${DIR}/key.pem`;
  const jwk = qordia('manifest', 'keygen', key);
  qordia('manifest', 'sign', '--key', key, '--for', place, file);
  return jwk.trim();
}

/** The desk opens, with its app and its dock. Returns what the audit record says of its manifest. */
function opens() {
  return drive(
    desk,
    `${DIR}/runtime.log`,
    async (port, pid) => {
      await openApp(port, appUrl);
      await page(port, 'module-qordia-dock.localhost', 60_000);
      const loaded = auditRecords(pid).find(({ type }) => type === 'manifest.loaded');
      const record = /** @type {Loaded} */ (/** @type {unknown} */ (loaded));
      named = record.desk.id;
      return record.manifest;
    },
    policy,
  );
}
