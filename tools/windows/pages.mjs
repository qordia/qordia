// The seventh part of `pnpm test:windows`: a page goes in and out of a frame a hundred times and keeps what it
// has, shows within 50 ms of the user picking its tab, and hears of a broadcast as soon behind another tab as
// in front. With a number, as in `node tools/windows/pages.mjs 10`, only the last two, once the tab has been
// behind for so many minutes. It clicks, and takes pictures of the screen, so leave the mouse alone, and it runs
// only where the desktop shows. Windows only.
import { deepEqual, equal, ok } from 'node:assert/strict';
import { once } from 'node:events';
import { setTimeout as sleep } from 'node:timers/promises';

import { WebSocketServer } from 'ws';

import { call, evaluate, info, poll, strips, until } from '../runtime/devtools.mjs';
import { build, drive, forget, startingDesk, writeDesk } from '../runtime/launch.mjs';
import { COLOURS, STRIP, become, opened, paint, tabAt } from './desk.mjs';
import { withPointer } from './pointer.mjs';

/** @typedef {import('../runtime/devtools.mjs').Page} Page */
/** @typedef {import('./pointer.mjs').Pointer} Pointer */

const ID = 'windows-pages-test';
const DIR = `target/${ID}`;
const PAGE =
  '<!doctype html><title>Test</title><textarea></textarea><div style="height: 5000px"></div>';
const APPS = ['a', 'b', 'c'];
/** How high the windows are, in logical pixels. */
const HEIGHT = 400;
const MOVES = 100;
const SWITCHES = 20;
/** How long the user waits at most for the page of the tab they pick, in ms. */
const SOON = 50;
const BROADCASTS = 20;
/** How much later a page behind another hears of a broadcast at most, in ms. */
const LATER = 20;
/** The time in the page, on the clock that all pages share, in ms. */
const NOW = 'performance.timeOrigin + performance.now()';

/** The minutes that a tab is behind first. */
const minutes = Number(process.argv[2] ?? 0);

/** The desk, as its test sees it: `b` and `c` are tabs of `a`, whose page asks for things. */
/** @typedef {{ pointer: Pointer, port: number, a: Page, b: Page, c: Page, ids: string[] }} Test */

build();
forget(ID);
const starting = startingDesk(ID, 'Windows pages test', APPS);
const apps = starting.apps.map((app) => ({ ...app, permissions: ['windows.manage'] }));
try {
  await drive(writeDesk(DIR, { ...starting, apps }, PAGE), `${DIR}/runtime.log`, (port, pid) =>
    withPointer(pid, async (pointer) => {
      if (!(await pointer.works())) return;
      const [a, b, c] = /** @type {[Page, Page, Page]} */ (await opened(port, APPS));
      const ids = [
        (await info(a)).instanceId,
        (await info(b)).instanceId,
        (await info(c)).instanceId,
      ];
      const test = { pointer, port, a, b, c, ids };
      if (minutes === 0) await keeps(test);
      await joins(test);
      if (minutes > 0) await sleep(minutes * 60_000);
      await hears(test);
      await switches(test);
    }),
  );
} finally {
  forget(ID);
}

/**
 * `b` goes into the frame of `a` and out again, and its page keeps its text, its place, its connection and
 * what it listens to.
 * @param {Test} test
 */
async function keeps({ port, a, b, ids: [ours = '', second = ''] }) {
  const server = new WebSocketServer({ host: '127.0.0.1', port: 0 });
  await once(server, 'listening');
  server.on('connection', (socket) => {
    socket.on('message', (said, isBinary) => {
      socket.send(said, { binary: isBinary });
    });
  });
  const { port: at } = /** @type {import('node:net').AddressInfo} */ (server.address());
  try {
    await evaluate(b, fill(`ws://127.0.0.1:${String(at)}`));
    await evaluate(a, "fdc3.joinUserChannel('fdc3.channel.1')");
    for (const instanceId of [ours, second]) {
      await call(a, 'resize_window', { instanceId, size: { width: 500, height: HEIGHT } });
    }
    const is = (/** @type {number} */ height) => {
      const has = async () => (await evaluate(b, 'innerHeight')) === height || undefined;
      return poll(has, 10_000, `b was not ${String(height)} high`, 20);
    };
    await is(HEIGHT);
    for (let move = 0; move < MOVES; move += 1) {
      await call(a, 'tab_window', { instanceId: second, onto: ours });
      await is(HEIGHT - STRIP);
      await call(a, 'untab_window', { instanceId: second });
      await is(HEIGHT);
      const told = JSON.stringify({ type: 'fdc3.instrument', id: { ticker: String(move) } });
      await evaluate(a, `fdc3.broadcast(${told})`);
      await evaluate(b, `kept.socket.send('${String(move)}')`);
    }
    const all = `kept.echoes.length === ${String(MOVES)} && kept.heard.length === ${String(MOVES)}`;
    await until(b, all, 10_000);
    deepEqual(await evaluate(b, '[text.value, text.selectionStart, scrollY]'), ['kept', 2, 700]);
    const each = Array.from({ length: MOVES }, (_, move) => String(move));
    deepEqual(await evaluate(b, '[kept.echoes, kept.heard]'), [each, each]);
    equal(server.clients.size, 1, 'the connection is the first one');
    // A frame that is done with waits for the next tabs, and any other goes.
    equal((await strips(port)).length, 1, 'one frame waits');
  } finally {
    server.close();
    for (const socket of server.clients) socket.terminate();
  }
  console.log(`a page kept what it has through ${String(MOVES)} moves in and out of a frame`);
}

/**
 * Has the page get text, a place, a connection to `url` and a listener. They are gone if it loads again.
 * @param {string} url
 */
function fill(url) {
  return `(async () => {
    globalThis.text = document.querySelector('textarea');
    text.value = 'kept';
    text.setSelectionRange(2, 2);
    scrollTo(0, 700);
    globalThis.kept = { echoes: [], heard: [], socket: new WebSocket('${url}') };
    kept.socket.onmessage = ({ data }) => void kept.echoes.push(data);
    await new Promise((open) => (kept.socket.onopen = open));
    await fdc3.addContextListener('fdc3.instrument', ({ id }) => void kept.heard.push(id.ticker));
    await fdc3.joinUserChannel('fdc3.channel.1');
  })()`;
}

/**
 * The three share a frame, with `c` in front.
 * @param {Test} test
 */
async function joins({ port, a, ids: [ours, second, third] }) {
  await paint(port, APPS);
  await call(a, 'tab_window', { instanceId: second, onto: ours });
  await call(a, 'tab_window', { instanceId: third, onto: ours });
  await become(a, 'shown', { a: false, b: false, c: true });
}

/**
 * `b`, behind, hears of what `a` broadcasts as soon as `c`, in front.
 * @param {Test} test
 */
async function hears({ a, b, c }) {
  for (const page of [b, c]) {
    await evaluate(
      page,
      `globalThis.times = [];
      fdc3.addContextListener('fdc3.contact', () => void times.push(${NOW}))
        .then(() => fdc3.joinUserChannel('fdc3.channel.2'))`,
    );
  }
  await evaluate(a, "fdc3.joinUserChannel('fdc3.channel.2')");
  for (let time = 0; time < BROADCASTS; time += 1) {
    await evaluate(a, "fdc3.broadcast({ type: 'fdc3.contact', id: { email: 'a@example.com' } })");
    await sleep(100);
  }
  const heard = async (/** @type {Page} */ page) => {
    await until(page, `times.length === ${String(BROADCASTS)}`, 10_000);
    return /** @type {number[]} */ (await evaluate(page, 'times'));
  };
  const [behind, front] = [await heard(b), await heard(c)];
  const most = Math.max(...behind.map((time, at) => time - (front[at] ?? 0)));
  ok(most <= LATER, `a page behind another heard ${most.toFixed(1)} ms later`);
  console.log(
    `a page behind another heard of each broadcast within ${most.toFixed(1)} ms of one in front`,
  );
}

/**
 * The user clicks the tabs of `b` and of `c` in turn, and sees the page of each soon, and nothing between.
 * @param {Test} test
 */
async function switches(test) {
  /** @type {[string, string][]} */
  const tabs = [
    ['c', COLOURS[0]],
    ['b', COLOURS[1]],
  ];
  /** @type {number[]} */
  const took = [];
  for (let time = 0; time < SWITCHES; time += 1) {
    const [[front, was], [next, is]] = /** @type {[[string, string], [string, string]]} */ (
      time % 2 ? tabs.toReversed() : tabs
    );
    const { x, y } = await tabAt(test, next, 0.3);
    const seen = await test.pointer.of('Click', front, Math.round(x), Math.round(y), 400);
    const [first, second = '', ...rest] = seen.split(' ').map((one) => one.split('@'));
    deepEqual([first?.[0], second[0], rest], [was, is, []], 'nothing blank');
    took.push(Number(second[1]));
  }
  const [first = 0, longest] = [took[0], Math.max(...took)];
  console.log(
    `the first switch took ${String(first)} ms, and ${String(SWITCHES)} took ${String(longest)} ms at most`,
  );
  ok(longest <= SOON, 'a page shows soon');
}
