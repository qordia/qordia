// The ninth part of `pnpm test:windows`: the example desk whose one app opens three of its routes as tabs,
// each with the title of its page, and which comes back so after the desk quit. Windows only.
import { deepEqual, equal } from 'node:assert/strict';
import { cpSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { setTimeout as sleep } from 'node:timers/promises';
import { isDeepStrictEqual } from 'node:util';

import { evaluate, info, pages, poll, stripOf, until } from '../runtime/devtools.mjs';
import { AUTOSAVE, build, drive, forget, holdsSecrets, notRun } from '../runtime/launch.mjs';
import { listen } from '../runtime/programs.mjs';
import { TAB_TITLES } from './desk.mjs';
import { withPointer } from './pointer.mjs';

/** @typedef {import('../runtime/devtools.mjs').Page} Page */

const ID = 'windows-routes-test';
const DIR = `target/${ID}`;
/** The route of each tab, and what its page and so the tab is called, in their order. */
const ROUTES = ['', '#/filled', '#/limits'];
const TITLES = ['Open orders', 'Filled orders', 'Limits'];
/** What the app is called. */
const APP = 'Orders';

build();
forget(ID);
/** @type {unknown} */
const manifest = JSON.parse(readFileSync('examples/orders-desk.json', 'utf8'));
const { platform, ...example } = /** @type {{ platform: object }} */ (manifest);
mkdirSync(DIR, { recursive: true });
cpSync('examples/orders/dist', `${DIR}/orders/dist`, { recursive: true });
cpSync('examples/branding', `${DIR}/branding`, { recursive: true });
const desk = `${DIR}/qordia.json`;
const state = { local: { autosaveSeconds: 5 } };
writeFileSync(desk, JSON.stringify({ ...example, platform: { ...platform, id: ID }, state }));
/** @param {(port: number, pid: number) => Promise<void>} test */
const run = (test) => drive(desk, `${DIR}/runtime.log`, test);
try {
  await run(async (port, pid) => {
    const [front] = await areTabs(port, pid);
    // Before the desk keeps what would tell the page that its others are there.
    await evaluate(front, 'void setTimeout(() => location.reload())');
    await sleep(AUTOSAVE);
    await areTabs(port, pid);
    await titles(port, front);
  });
  if (holdsSecrets()) {
    await run(async (port, pid) => {
      await areTabs(port, pid);
      await sleep(2_000);
      equal((await views(port)).length, ROUTES.length, 'the app opened its views once');
    });
  } else {
    notRun('windows', 'The desk cannot keep its layout on disk here, so it did not start again.');
  }
  console.log('windows: one app opens at three routes as tabs, and comes back so');
} finally {
  forget(ID);
}

/**
 * The pages of the app's windows.
 * @param {number} port
 */
async function views(port) {
  return (await pages(port)).filter(({ url }) => url.includes('app-orders.'));
}

/**
 * The windows of the app are the tabs of one frame, which the user sees by the title of the page in front.
 * Answers their pages, in the order of the tabs.
 * @param {number} port
 * @param {number} pid
 * @returns {Promise<[Page, ...Page[]]>}
 */
async function areTabs(port, pid) {
  const inOrder = async () => {
    // A page may not have loaded yet.
    const told = (await views(port)).map((page) =>
      info(page).then(
        ({ instanceId, tabs, title }) => [{ page, title, at: tabs.indexOf(instanceId) }],
        () => [],
      ),
    );
    const all = (await Promise.all(told)).flat().sort((a, b) => a.at - b.at);
    const places = all.map(({ at }) => at);
    return isDeepStrictEqual(places, [...ROUTES.keys()]) ? all : undefined;
  };
  const tabs = await poll(inOrder, 60_000, 'the app has no three tabs');
  const routes = await Promise.all(tabs.map(({ page }) => evaluate(page, 'location.hash')));
  deepEqual(routes, ROUTES);
  deepEqual(new Set(tabs.map(({ title }) => title)), new Set([APP]), 'apps see its own title');
  await called(port, TITLES);
  await withPointer(pid, (pointer) => pointer.seen(TITLES[0] ?? ''));
  return /** @type {[Page, ...Page[]]} */ (tabs.map(({ page }) => page));
}

/**
 * The tab in front follows the title of `page`, and has the app's when the page has none or is another
 * site's, as when it signs in.
 * @param {number} port
 * @param {Page} page
 */
async function titles(port, page) {
  const [, ...others] = TITLES;
  for (const [title, shown] of [
    ['', APP],
    ['Orders \u202eof today', 'Orders of today'],
  ]) {
    await evaluate(page, `document.title = ${JSON.stringify(title)}`);
    await called(port, [String(shown), ...others]);
  }
  const site = createServer((_, reply) => {
    reply.setHeader('content-type', 'text/html').end('<!doctype html><title>Sign in</title>');
  });
  const at = await listen(site);
  try {
    await evaluate(page, `location.href = 'http://127.0.0.1:${String(at)}/'`);
    await until(page, "document.title === 'Sign in'", 10_000);
    await called(port, [APP, ...others]);
  } finally {
    site.close();
  }
}

/**
 * Waits until the tabs have `titles`.
 * @param {number} port
 * @param {string[]} titles
 */
async function called(port, titles) {
  const strip = await stripOf(port, titles[0] ?? '');
  const same = async () =>
    isDeepStrictEqual(await evaluate(strip, TAB_TITLES), titles) || undefined;
  await poll(same, 10_000, `the tabs are not called ${titles.join(', ')}`);
}
