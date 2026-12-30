// Snapping without the pointer, from a window's own menu, as Alt+Space opens it.
import { deepEqual } from 'node:assert/strict';

import { both, grid, together } from './desk.mjs';

/** @typedef {import('./pointer.mjs').Pointer} Pointer */

/**
 * The last of the eight windows leaves the group, goes to the other end of it, and leaves again, all from
 * the keyboard. Then it is put back.
 * @param {Pointer} pointer
 */
export async function byKeyboard(pointer) {
  const were = await both(pointer, 'a', 'h');
  await pick(pointer, 'h', 'G');
  await pointer.drag('a', 'title', 30, 20);
  deepEqual(await pointer.seen('h'), were[1], 'h has left the group');
  // Snap to, a, to its left.
  await pick(pointer, 'h', 'PAL');
  const [a, h] = await both(pointer, 'a', 'h');
  deepEqual([h.right, h.top], [a.left, a.top], 'h is to the left of a');
  await pointer.drag('a', 'title', 40, 50);
  await together(pointer, 'a', 'h', [40, 50], [a, h]);
  // Snap to, d, below it.
  await pick(pointer, 'h', 'PDB');
  await grid(pointer);
  console.log('by keyboard alone, windows snap and part');
}

/**
 * Picks in the menu of the window titled `title` with a letter for each item.
 * @param {Pointer} pointer
 * @param {string} title
 * @param {string} letters
 */
async function pick(pointer, title, letters) {
  // A click on its title bar gives it the keyboard, as Alt+Tab does.
  await pointer.drag(title, 'title', 0, 0);
  await pointer.type(title, 'alt space', letters);
}
