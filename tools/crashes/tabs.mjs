// The second part of `pnpm test:crashes`: two apps, each with a browser profile of its own, share a frame.
// When the page of one ends or hangs, it comes back as the tab it was, and the other goes on. So do both
// when the strip above them fails, and once WebView2's browser process ends they share a frame as before.
// Windows only. See docs/resilience.md.
import { deepEqual } from 'node:assert/strict';
import { isDeepStrictEqual } from 'node:util';

import {
  call,
  crash,
  evaluate,
  info,
  openApp,
  page as pageAt,
  poll,
} from '../runtime/devtools.mjs';
import { back, goesOn, hang, kill, mark } from '../runtime/failing.mjs';
import { BROWSER, build, drive, forget, startingDesk, writeDesk } from '../runtime/launch.mjs';
import { click, windowIs } from '../runtime/window.mjs';

/** @typedef {import('../runtime/devtools.mjs').Page} Page */

const DIR = 'target/crashes-tabs';
const ID = 'crashes-tabs-test';
const [A, B, STRIP] = ['app-a.localhost', 'app-b.localhost', '/strip'];

build();
forget(ID);
const starting = startingDesk(ID, 'Crashed tabs test', ['a', 'b']);
const apps = starting.apps.map((app) => ({ ...app, permissions: ['windows.manage'] }));
try {
  const desk = writeDesk(DIR, { ...starting, apps });
  await drive(desk, `${DIR}/runtime.log`, async (port, pid) => {
    const [a, b] = [await openApp(port, A), await openApp(port, B)];
    const [ours, theirs] = [await info(a), await info(b)];
    await call(a, 'tab_window', { instanceId: theirs.instanceId, onto: ours.instanceId });
    // b is where a is once it is a tab, and the desk hears of it a moment later.
    const { position } = ours;
    const joined = async () => {
      const { shown, position: at } = await info(b);
      return (shown && isDeepStrictEqual(at, position)) || undefined;
    };
    await poll(joined, 10_000, 'b did not join a');
    await ends(port, A, B);
    await ends(port, B, A);
    await hangs(port, pid);
    await loses(port);
    await restarts(port, pid);
    await givesUp(port);
  });
} finally {
  forget(ID);
}
console.log('Crashes: tabs come back as they were.');

/**
 * What the desk says of the windows of both apps, but for which has the keyboard.
 * @param {number} port
 */
async function said(port) {
  const both = [await pageAt(port, A, 10_000), await pageAt(port, B, 10_000)];
  const windows = await Promise.all(both.map(info));
  return windows.map((window) => ({ ...window, focused: false }));
}

/**
 * The page at `part` crashes, and the one at `other` does not notice.
 * @param {number} port
 * @param {string} part
 * @param {string} other
 */
async function ends(port, part, other) {
  const before = await said(port);
  const [crashes] = /** @type {[Page]} */ (await mark(port, [part, other]));
  await crash(crashes);
  await asBefore(port, before, part, other);
}

/**
 * `b`, in front, hangs, and the user has it loaded again.
 * @param {number} port
 * @param {number} pid
 */
async function hangs(port, pid) {
  const before = await said(port);
  const [b] = /** @type {[Page]} */ (await mark(port, [B, A]));
  await hang(pid, b, 'b');
  await asBefore(port, before, B, A);
}

/**
 * The strip crashes, and has its tabs again.
 * @param {number} port
 */
async function loses(port) {
  const before = await said(port);
  await mark(port, [A, B]);
  await crash(await pageAt(port, STRIP, 10_000));
  await hasTabs(port);
  deepEqual(await said(port), before);
  for (const part of [A, B]) await goesOn(port, part);
}

/**
 * WebView2's browser process ends, and with it every page.
 * @param {number} port
 * @param {number} pid
 */
async function restarts(port, pid) {
  const { instanceId } = await info(await pageAt(port, A, 10_000));
  await call(await pageAt(port, A, 10_000), 'maximize_window', { instanceId });
  await windowIs(pid, 'b', 'maximised');
  const before = await said(port);
  click(pid, 'b');
  await hasKeyboard(port);
  await mark(port, [A, B]);
  kill(ID, BROWSER);
  await Promise.all([back(port, A), back(port, B)]);
  await hasTabs(port);
  await windowIs(pid, 'b', 'maximised');
  const same = async () => isDeepStrictEqual(await said(port), before) || undefined;
  await poll(same, 10_000, 'the two are not as they were');
  await hasKeyboard(port);
}

/**
 * The strip goes on crashing, and the apps have windows of their own again.
 * @param {number} port
 */
async function givesUp(port) {
  await mark(port, [A, B]);
  // It has crashed once before.
  for (let more = 0; more < 2; more += 1) {
    await crash(await pageAt(port, STRIP, 10_000));
    await hasTabs(port);
  }
  await crash(await pageAt(port, STRIP, 10_000));
  const apart = async () => {
    const windows = await said(port);
    return windows.every(({ tabs, shown }) => shown && tabs.length === 0) || undefined;
  };
  await poll(apart, 10_000, 'the two share a frame that has no strip');
  for (const part of [A, B]) await goesOn(port, part);
}

/**
 * The keyboard is in the window that shows `b`.
 * @param {number} port
 */
async function hasKeyboard(port) {
  const has = async () => (await info(await pageAt(port, B, 10_000))).focused || undefined;
  await poll(has, 10_000, 'b does not have the keyboard');
}

/**
 * The strip shows both tabs. One that has crashed does not answer.
 * @param {number} port
 */
async function hasTabs(port) {
  const both = async () => {
    const strip = await pageAt(port, STRIP, 30_000);
    const count = "document.querySelectorAll('[role=tab]').length === 2 || undefined";
    return evaluate(strip, count, 2_000).catch(() => undefined);
  };
  await poll(both, 30_000, 'the strip did not come back');
}

/**
 * The page at `part` is back, and all is as it was `before`. The one at `other` went on.
 * @param {number} port
 * @param {Awaited<ReturnType<typeof said>>} before
 * @param {string} part
 * @param {string} other
 */
async function asBefore(port, before, part, other) {
  await back(port, part);
  deepEqual(await said(port), before);
  await goesOn(port, other);
}
