// A workspace the user saves, with a group and a maximised window.
import { deepEqual } from 'node:assert/strict';
import { setTimeout as sleep } from 'node:timers/promises';

import { call, openApp, restoreWorkspace } from '../runtime/devtools.mjs';
import { areBack, both, grid, opened, settled, together } from './desk.mjs';

/** @typedef {import('./pointer.mjs').Pointer} Pointer */

/**
 * The eight windows come back from a workspace as they were saved, one of them maximised.
 * @param {Pointer} pointer
 * @param {number} port
 */
export async function workspace(pointer, port) {
  const were = await settled(pointer);
  const now = await again(pointer, port);
  areBack(now, were);
  deepEqual(await again(pointer, port), now, 'they do not wander from one time to the next');
  await grid(pointer);
  const before = await both(pointer, 'a', 'h');
  await pointer.drag('a', 'title', 50, 40);
  await together(pointer, 'a', 'h', [50, 40], before);
  console.log('a workspace comes back with its group and its maximised window');
}

/**
 * Saves the desk with `h` maximised, takes the group apart, restores it, and answers where the windows
 * are with `h` as before.
 * @param {Pointer} pointer
 * @param {number} port
 */
async function again(pointer, port) {
  await pointer.show('h', 'maximised');
  // The desk hears of a window's place within a moment.
  await sleep(500);
  const page = await openApp(port, 'app-a.localhost');
  await call(page, 'save_workspace', { name: 'Morning' });
  await pointer.show('h', '');
  await pointer.drag('d', 'title', 300, 200, 'ctrl');
  await restoreWorkspace(page, 'Morning');
  await openApp(port, 'app-a.localhost', new Set([page.id]));
  await pointer.becomes('h', 'maximised');
  await opened(port);
  await pointer.show('h', '');
  return settled(pointer);
}
