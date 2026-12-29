// The third part of `pnpm test:windows`: an app snaps, minimises, maximises and restores windows from its
// code.
// It needs no pointer. Windows only.
import { deepEqual, rejects } from 'node:assert/strict';
import { isDeepStrictEqual } from 'node:util';

import { call, evaluate, info, openApp, poll, windows } from '../runtime/devtools.mjs';
import { build, drive, forget, startingDesk, testApp, writeDesk } from '../runtime/launch.mjs';
import { both, settled, together } from './desk.mjs';
import { withPointer } from './pointer.mjs';

/** @typedef {import('../runtime/devtools.mjs').Page} Page */
/** @typedef {import('../runtime/devtools.mjs').WindowInfo} WindowInfo */
/** @typedef {import('./pointer.mjs').Pointer} Pointer */

const ID = 'windows-control-test';
const DIR = `target/${ID}`;
/** Small, so that all of them have room on any screen. */
const SIZE = { width: 400, height: 200 };

build();
forget(ID);
const starting = startingDesk(ID, 'Windows control test', ['a', 'b']);
const permissions = ['apps.launch', 'windows.manage'];
const apps = [...starting.apps, testApp('c')].map((app) => ({ ...app, permissions }));
const desk = writeDesk(DIR, { ...starting, apps });
try {
  await drive(desk, `${DIR}/runtime.log`, async (port, pid) => {
    const [a, b] = [await openApp(port, 'app-a.'), await openApp(port, 'app-b.')];
    await withPointer(pid, async (pointer) => {
      await groups(pointer, a, b);
      await beside(pointer, a);
      await states(pointer, a, b);
    });
  });
  console.log('windows: an app controls them from its code');
} finally {
  forget(ID);
}

/**
 * The app of `a` snaps the window of `b` to the right of its own, and moves both. They end as that.
 * @param {Pointer} pointer
 * @param {Page} a
 * @param {Page} b
 */
async function groups(pointer, a, b) {
  const [{ instanceId: ours }, { instanceId: theirs }] = [await info(a), await info(b)];
  for (const instanceId of [ours, theirs]) {
    await call(a, 'resize_window', { instanceId, size: SIZE });
  }
  const snap = () => call(a, 'snap_window', { instanceId: theirs, to: ours, side: 'right' });
  // At once, before the desk hears where they are.
  await call(a, 'move_window', { instanceId: ours, position: { x: 40, y: 40 } });
  await snap();
  await become(a, 'snapped', { a: 1, b: 1 });
  const [left, right] = await still(pointer, 'a', 'b');
  deepEqual([right.left, right.top], [left.right, left.top], 'b is right of a');

  await call(a, 'move_window', { instanceId: ours, position: { x: 70, y: 60 }, group: true });
  await still(pointer, 'a', 'b');
  const scale = await pointer.scale('a');
  await together(pointer, 'a', 'b', [30 * scale, 20 * scale], [left, right]);

  await call(a, 'unsnap_window', { instanceId: theirs });
  await become(a, 'snapped', { a: 0, b: 0 });
  await call(a, 'maximize_window', { instanceId: theirs });
  await become(a, 'state', { a: 'normal', b: 'maximized' });
  await rejects(snap(), /maximised/);
  await call(a, 'restore_window', { instanceId: theirs });
  await become(a, 'state', { a: 'normal', b: 'normal' });
  await snap();
  await become(a, 'snapped', { a: 1, b: 1 });
}

/**
 * The app of `a` opens a window below its own, which is there at once, and closes it.
 * @param {Pointer} pointer
 * @param {Page} a
 */
async function beside(pointer, a) {
  const { instanceId } = await info(a);
  const args = { appId: 'c', size: SIZE, snapTo: { instanceId, side: 'bottom' } };
  const opened = /** @type {WindowInfo} */ (await call(a, 'launch_app', args));
  await become(a, 'snapped', { a: 2, b: 2, c: 2 });
  const [above, below] = await still(pointer, 'a', 'c');
  deepEqual([below.left, below.top], [above.left, above.bottom], 'c is below a');
  const now = (await windows(a)).find((window) => window.appId === 'c');
  deepEqual(now?.position, opened.position, 'and was as it opened');
  await call(a, 'close_window', { instanceId: opened.instanceId });
  await become(a, 'snapped', { a: 1, b: 1 });
}

/**
 * What the user sees of two windows, once they are still.
 * @param {Pointer} pointer
 * @param {string} one
 * @param {string} other
 */
async function still(pointer, one, other) {
  await settled(pointer, [one, other]);
  return both(pointer, one, other);
}

/**
 * The app of `a` changes the window of `b`, which is snapped to its own.
 * @param {Pointer} pointer
 * @param {Page} a
 * @param {Page} b
 */
async function states(pointer, a, b) {
  const were = await settled(pointer, ['a', 'b']);
  const { instanceId } = await info(b);
  const press = (/** @type {string} */ what) => call(a, `${what}_window`, { instanceId });
  await press('minimize');
  await become(a, 'state', { a: 'minimized', b: 'minimized' });
  await press('restore');
  await become(a, 'state', { a: 'normal', b: 'normal' });
  await press('maximize');
  await become(a, 'state', { a: 'normal', b: 'maximized' });
  await pointer.becomes('b', 'maximised');
  await press('restore');
  await become(a, 'state', { a: 'normal', b: 'normal' });
  deepEqual(await settled(pointer, ['a', 'b']), were, 'both are where they were');

  // Only a user has a page fill the screen, or DevTools as one.
  await evaluate(b, 'document.documentElement.requestFullscreen()', 10_000, true);
  await become(a, 'state', { a: 'normal', b: 'maximized' });
  const full = await settled(pointer, ['b']);
  await press('maximize');
  await press('restore');
  deepEqual(await settled(pointer, ['b']), full, 'only its page ends that');
  await evaluate(b, 'document.exitFullscreen()');
  await become(a, 'state', { a: 'normal', b: 'normal' });
  deepEqual(await settled(pointer, ['a', 'b']), were, 'and are again');
}

/**
 * Waits until the desk says that `key` of each app's window is as in `expected`, or for windows that are
 * snapped together, that there are so many.
 * @param {Page} page
 * @param {'state' | 'snapped'} key
 * @param {Record<string, string | number>} expected
 */
async function become(page, key, expected) {
  const said = async () => {
    const all = (await windows(page)).map((window) => {
      const value = window[key];
      return [window.appId, typeof value === 'string' ? value : value.length];
    });
    return isDeepStrictEqual(Object.fromEntries(all), expected) || undefined;
  };
  await poll(said, 10_000, `${key} was not ${JSON.stringify(expected)}`);
}
