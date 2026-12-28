// A registry for `pnpm test:create`, as npm sees one: it serves the packages a release would publish
// from their tarballs, and sends npm on to the public registry for every other package. Nothing is
// published to it, so the test needs no account and leaves nothing behind.
import { createHash } from 'node:crypto';
import { createReadStream, mkdtempSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { basename, join } from 'node:path';

import { listen, stopServer, untar } from '../runtime/programs.mjs';

/** Where npm finds every other package. */
const UPSTREAM = 'https://registry.npmjs.org/';
/** Names a release publishes, which npm must never take from the public registry in a test. */
const OURS = /^(@qordia\/|create-qordia$)/;

/**
 * A package this registry holds: its `package.json`, its tarball, and what npm checks it by.
 * @typedef {{
 *   manifest: Record<string, unknown> & { name: string, version: string },
 *   file: string,
 *   integrity: string,
 *   shasum: string,
 * }} Held
 */

/**
 * Serves the tarballs in the folder `packs` on a free port of this computer. Returns its URL, ending
 * in /, and a function that stops it.
 * @param {string} packs
 */
export async function serveRegistry(packs) {
  const tarballs = readdirSync(packs).filter((file) => file.endsWith('.tgz'));
  const held = new Map(
    tarballs.map((file) => {
      const each = heldIn(join(packs, file));
      return [each.manifest.name, each];
    }),
  );
  let base = '';
  const server = createServer((request, response) => {
    const path = decodeURIComponent(new URL(request.url ?? '/', 'http://x').pathname.slice(1));
    const [name, tarball] = path.split('/-/');
    const found = name === undefined ? undefined : held.get(name);
    if (found === undefined && OURS.test(name ?? '')) {
      response.writeHead(404).end();
    } else if (found === undefined) {
      response.writeHead(302, { location: `${UPSTREAM}${(request.url ?? '/').slice(1)}` }).end();
    } else if (tarball === undefined) {
      response.writeHead(200, { 'content-type': 'application/json' });
      response.end(JSON.stringify(packument(found, base)));
    } else {
      response.writeHead(200, { 'content-type': 'application/octet-stream' });
      createReadStream(found.file).pipe(response);
    }
  });
  base = `http://127.0.0.1:${String(await listen(server))}/`;
  return { url: base, stop: () => stopServer(server) };
}

/**
 * What npm asks a registry for about the package `held`: its one version, as the latest, and where
 * its tarball is on the registry at `base`.
 * @param {Held} held
 * @param {string} base
 */
function packument({ manifest, file, integrity, shasum }, base) {
  const tarball = `${base}${manifest.name}/-/${basename(file)}`;
  const version = { ...manifest, _id: `${manifest.name}@${manifest.version}` };
  return {
    name: manifest.name,
    'dist-tags': { latest: manifest.version },
    versions: { [manifest.version]: { ...version, dist: { tarball, integrity, shasum } } },
  };
}

/**
 * The package in the tarball `file`.
 * @param {string} file
 * @returns {Held}
 */
function heldIn(file) {
  const into = mkdtempSync(join(tmpdir(), 'qordia-registry-'));
  try {
    untar(file, into, 'package/package.json');
    /** @type {unknown} */
    const parsed = JSON.parse(readFileSync(join(into, 'package', 'package.json'), 'utf8'));
    const bytes = readFileSync(file);
    return {
      manifest: /** @type {Held['manifest']} */ (parsed),
      file,
      integrity: `sha512-${createHash('sha512').update(bytes).digest('base64')}`,
      shasum: createHash('sha1').update(bytes).digest('hex'),
    };
  } finally {
    rmSync(into, { recursive: true, force: true });
  }
}
