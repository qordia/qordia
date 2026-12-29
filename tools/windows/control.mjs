// The third part of `pnpm test:windows`: an app minimises, maximises and restores windows from its code.
// It needs no pointer. Windows only.
import { deepEqual } from 'node:assert/strict';
import { isDeepStrictEqual } from 'node:util';

import { call, evaluate, info, openApp, poll, windows } from '../runtime/devtools.mjs';
import { build, drive, forget, startingDesk, writeDesk } from '../runtime/launch.mjs';
import { pickInMenu } from '../runtime/window.mjs';
import { settled } from './desk.mjs';
import { withPointer } from './pointer.mjs';

/** @typedef {import('../runtime/devtools.mjs').Page} Page */
/** @typedef {import('./pointer.mjs').Pointer} Pointer */

const ID = 'windows-control-test';
const DIR = `target/${ID}`;

build();
forget(ID);
const starting = startingDesk(ID, 'Windows control test', ['a', 'b']);
const apps = starting.apps.map((app) => ({ ...app, permissions: ['windows.manage'] }));
const desk = writeDesk(DIR, { ...starting, apps });
try {
  await drive(desk, `${DIR}/runtime.log`, async (port, pid) => {
    const [a, b] = [await openApp(port, 'app-a.'), await openApp(port, 'app-b.')];
    await pickInMenu(pid, 'b', 'Sna&p to > a > To its &right');
    await become(a, 'snapped', { a: 1, b: 1 });
    await withPointer(pid, (pointer) => states(pointer, a, b));
  });
  console.log('windows: an app controls them from its code');
} finally {
  forget(ID);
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
