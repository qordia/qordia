// `pnpm test:isolation`: runs a desk on the real runtime whose apps are all on one origin, where only
// their profiles keep them apart. It checks that an app reads nothing another keeps: no cookie, not
// even one from the server that scripts cannot see, no storage, no database and no cache. It checks
// that two apps that share a `session` do read each other's, so the check would see a leak. Then it
// runs the desk with `state.local.mode` `memory`, and checks that nothing the pages keep reaches the
// disk, where the first run found it. Windows only. See docs/data-protection.md.
import { deepEqual } from 'node:assert/strict';
import { mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { join } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';

import { evaluate, openApp, poll } from '../runtime/devtools.mjs';
import { build, deskFolders, drive, forget, testApp } from '../runtime/launch.mjs';
import { listen } from '../runtime/programs.mjs';
import { scan } from '../state/scan.mjs';

/** @typedef {import('../runtime/devtools.mjs').Page} Page */

const DIR = 'target/isolation';
const ID = 'isolation-test';
/** What every app keeps starts with this, which no other file on the computer holds. */
const MARK = `qordia-isolation-${String(process.pid)}`;

/** What the page can read of what any app kept, under each way a page has to keep something. */
const READ = `(async () => {
  const cookies = await (await fetch('/cookies')).text();
  const cache = await caches.open('kept');
  const databases = (await indexedDB.databases()).map(({ name }) => name);
  const all = [localStorage.getItem('kept'), ...cookies.split('; '), ...databases];
  const cached = (await cache.keys()).map(({ url }) => new URL(url).pathname.slice(1));
  return [...all, ...cached].filter((it) => it).sort();
})()`;

build();
rmSync(DIR, { recursive: true, force: true });
mkdirSync(DIR, { recursive: true });
const server = createServer(answer);
const port = await listen(server);
try {
  const took = await run('cache', async () => {
    const start = Date.now();
    const written = () => Promise.resolve(onDisk() || undefined);
    await poll(written, 60_000, 'what the pages keep did not reach the disk');
    return Date.now() - start;
  });
  await run('memory', () => sleep(2 * took));
  const found = scan(deskFolders(ID), {});
  deepEqual(found.where(MARK), [], 'what the pages of a desk in memory keep reached the disk');
  console.log('Each app read only what it keeps, or its session, and memory left nothing on disk.');
} finally {
  server.close();
  forget(ID);
}

/**
 * Runs the desk with `mode`, has an app of each kind keep something, and checks what every app reads.
 * Then waits for `after`, and gives what it gives.
 * @template T
 * @param {'cache' | 'memory'} mode
 * @param {() => Promise<T>} after
 */
async function run(mode, after) {
  forget(ID);
  return drive(writeManifest(mode), join(DIR, `${mode}.log`), async (devTools) => {
    const open = (/** @type {string} */ id) => openApp(devTools, `/${id}/`);
    const [alone, other, sharing, partner] = await Promise.all([
      open('alone'),
      open('other'),
      open('sharing'),
      open('partner'),
    ]);
    for (const target of [alone, other, sharing, partner]) {
      deepEqual(await evaluate(target, READ), [], `${target.url} starts with something`);
    }
    const ofAlone = await keep(alone, 'alone');
    deepEqual(await evaluate(alone, READ), ofAlone);
    deepEqual(await evaluate(other, READ), [], 'an app reads what another keeps');
    const ofSharing = await keep(sharing, 'sharing');
    deepEqual(await evaluate(partner, READ), ofSharing, 'a session is not shared');
    deepEqual(await evaluate(other, READ), [], 'an app reads what a session keeps');
    deepEqual(await evaluate(alone, READ), ofAlone);
    return after();
  });
}

/**
 * Keeps something in `target` in each way a page has, named for `app`, and gives what `READ` then
 * finds.
 * @param {Page} target
 * @param {string} app
 */
async function keep(target, app) {
  const mark = `${MARK}-${app}`;
  const script = `(async () => {
    localStorage.setItem('kept', '${mark}-local');
    document.cookie = 'script=${mark}; max-age=3600; path=/';
    await fetch('/keep?as=${mark}');
    await (await caches.open('kept')).put('/${mark}-cached', new Response('kept'));
    await new Promise((done, fail) => {
      const opened = indexedDB.open('${mark}-database');
      opened.onsuccess = () => { opened.result.close(); done(); };
      opened.onerror = fail;
    });
  })()`;
  await evaluate(target, script);
  const kept = [`${mark}-local`, `script=${mark}`, `server=${mark}`];
  return [...kept, `${mark}-cached`, `${mark}-database`].sort();
}

/** Whether a file that can be read while the desk runs holds what a page kept. */
function onDisk() {
  return deskFolders(ID).some((folder) =>
    readdirSync(folder, { recursive: true, withFileTypes: true }).some((entry) => {
      try {
        return entry.isFile() && readFileSync(join(entry.parentPath, entry.name)).includes(MARK);
      } catch {
        // WebView2 locks some files while it runs, and deletes others.
        return false;
      }
    }),
  );
}

/**
 * Answers an app's page: with the cookies it sent, with a cookie no script can read, or with an
 * empty page.
 * @param {import('node:http').IncomingMessage} request
 * @param {import('node:http').ServerResponse} response
 */
function answer(request, response) {
  const { pathname, searchParams } = new URL(request.url ?? '/', 'http://localhost');
  if (pathname === '/cookies') {
    response.end(request.headers.cookie ?? '');
    return;
  }
  if (pathname === '/keep') {
    const value = `server=${searchParams.get('as') ?? ''}; HttpOnly; Max-Age=3600; Path=/`;
    response.setHeader('Set-Cookie', value);
  }
  response.setHeader('Content-Type', 'text/html');
  response.end('<!doctype html><title>Test</title>');
}

/**
 * Writes the desk's manifest, with `mode` for what it keeps on this computer, and returns its path.
 * @param {'cache' | 'memory'} mode
 */
function writeManifest(mode) {
  const app = (/** @type {string} */ appId) => ({
    ...testApp(appId),
    details: { url: `http://localhost:${String(port)}/${appId}/` },
  });
  const session = 'partners';
  const sharing = [app('sharing'), app('partner')].map((it) => ({ ...it, session }));
  const apps = [app('alone'), app('other'), ...sharing];
  const manifest = {
    platform: { id: ID, name: 'Isolation test', startWorkspace: 'all' },
    apps,
    workspaces: [{ id: 'all', title: 'All', apps: apps.map(({ appId }) => ({ appId })) }],
    modules: [],
    state: { local: { mode } },
  };
  const file = join(DIR, 'qordia.json');
  writeFileSync(file, JSON.stringify(manifest));
  return file;
}
