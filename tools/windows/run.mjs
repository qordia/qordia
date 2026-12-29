// The first half of `pnpm test:windows`: drags the windows of the real runtime with the pointer, and
// checks that they meet each other to the pixel, stay together, and come back so. It takes the mouse for
// two minutes, so leave that alone, and it runs only where the desktop shows: not in a locked or
// disconnected session. Windows only. See docs/windows.md.
import { deepEqual, equal, ok, rejects } from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { setTimeout as sleep } from 'node:timers/promises';

import { call, openApp } from '../runtime/devtools.mjs';
import {
  AUTOSAVE,
  build,
  drive,
  forget,
  notRun,
  startingDesk,
  testPolicy,
  writeDesk,
} from '../runtime/launch.mjs';
import { APPS, COLOURS, both, grid, opened, paint, settled, together } from './desk.mjs';
import { byKeyboard } from './keyboard.mjs';
import { withPointer } from './pointer.mjs';
import { workspace } from './workspace.mjs';

/** @typedef {import('./pointer.mjs').Pointer} Pointer */

const ID = 'windows-test';
const DIR = `target/${ID}`;
const LOG = `${DIR}/runtime.log`;
const SNAP = 'qordia.desk.snapWindows';
/** How long a screen shows one picture, in ms: 60 a second. */
const PICTURE = 1000 / 60;

build();
forget(ID);
const starting = startingDesk(ID, 'Windows test', APPS);
const manifest = {
  ...starting,
  // The first saves workspaces and changes a setting.
  apps: starting.apps.map((app) => ({
    ...app,
    permissions: ['workspaces.manage', 'settings.manage'],
  })),
  state: { local: { autosaveSeconds: 5 } },
};
const desk = writeDesk(DIR, manifest);
/**
 * Runs `test` on the desk, with a pointer for its windows and the port of its DevTools.
 * @template T
 * @param {(pointer: Pointer, port: number) => Promise<T>} test
 * @param {Record<string, string>} [env]
 */
const run = (test, env) =>
  drive(desk, LOG, (port, pid) => withPointer(pid, (pointer) => test(pointer, port)), env);
try {
  if (await run(first, { QORDIA_LOG: 'info,qordia_adapter_tauri=debug' })) {
    await run(second);
    const apart = { ...manifest, windows: { snap: false } };
    writeDesk(DIR, apart);
    const locked = testPolicy(DIR, 'locked', { LockedSettings: [SNAP] });
    await run(off, locked);
    console.log('windows: all checks passed');
  }
} finally {
  forget(ID);
}

/**
 * Whether the pointer moves here, and what it drags does as it should. All of it fits on a screen of 1920
 * by 1080 at 150%, clear of the edges that windows would meet there.
 * @param {Pointer} pointer
 * @param {number} port
 */
async function first(pointer, port) {
  if ((await pointer.ask('Works')) !== 'True') {
    notRun('windows', 'Nothing can move the pointer here: unlock the session, or connect to it.');
    return false;
  }
  await paint(port);
  const unit = await pointer.scale('a');
  await meet(pointer, unit);
  await edges(pointer, unit);
  await show(pointer);
  await free(pointer, unit);
  await eight(pointer, unit);
  await across(pointer, unit);
  await sleep(AUTOSAVE);
  return true;
}

/**
 * Two windows meet to the pixel, and move as one from then on.
 * @param {Pointer} pointer
 * @param {number} unit how many pixels one of a screen without scaling is
 */
async function meet(pointer, unit) {
  // The others are met by nothing until they are back.
  for (const app of APPS.slice(2)) await pointer.show(app, 'minimised');
  const size = 300 * unit;
  const a = await pointer.put('a', 300, 200, size, size);
  await pointer.put('b', a.right + 200, 260, size, size);
  // Short of it by less than the reach, across and down.
  const b = await pointer.drag('b', 'title', -200 + 8, -60 + 9);
  deepEqual([b.left, b.top], [a.right, a.top], 'b meets a, and lines up with it');
  await pointer.drag('a', 'title', 150, 130);
  await together(pointer, 'a', 'b', [150, 130], [a, b]);
  // What Escape takes back, it takes back for all of them.
  const before = await both(pointer, 'a', 'b');
  await pointer.drag('b', 'title', 200, 90, 'escape');
  deepEqual(await both(pointer, 'a', 'b'), before, 'Escape puts the two back');
  await pointer.drag('b', 'title', 150, 90, 'ctrl escape');
  deepEqual(await both(pointer, 'a', 'b'), before, 'also one that went alone');
  await pointer.drag('b', 'title', 40, 30);
  await together(pointer, 'a', 'b', [40, 30], before);
  console.log('windows meet and move as one');
}

/**
 * The edge that two windows share moves for both, as far as each may get smaller, and the edge of a
 * window alone meets that of another.
 * @param {Pointer} pointer
 * @param {number} unit
 */
async function edges(pointer, unit) {
  const [a, b] = await both(pointer, 'a', 'b');
  await pointer.drag('a', 'right', 70, 0);
  let now = await both(pointer, 'a', 'b');
  deepEqual([now[0].right, now[1].left, now[1].right], [a.right + 70, a.right + 70, b.right]);
  await pointer.drag('a', 'right', 400 * unit, 0);
  now = await both(pointer, 'a', 'b');
  equal(now[0].right, now[1].left, 'the two still touch');
  equal(now[1].right, b.right, 'b gets smaller and stays');
  const least = now[1].right - now[1].left;
  ok(least >= 200 * unit && least < 300 * unit, `b is still ${String(least)} wide`);
  await pointer.drag('a', 'right', b.left - now[0].right, 0);
  await pointer.show('c', '');
  const c = await pointer.put('c', b.right + 150, a.top, 300 * unit, 300 * unit);
  const met = await pointer.drag('c', 'left', b.right - c.left + 7, 0);
  deepEqual([met.left, met.right], [b.right, c.right], "c's edge meets b's");
  console.log('shared edges move for both, and edges meet');
  // Out of the group, which would minimise with it.
  await pointer.drag('c', 'title', 100, 100, 'ctrl');
  await pointer.show('c', 'minimised');
}

/**
 * A group comes to the front, minimises and comes back as one, and waits for one that is maximised.
 * @param {Pointer} pointer
 */
async function show(pointer) {
  const before = await both(pointer, 'a', 'b');
  await pointer.show('d', '');
  await pointer.put('d', before[0].left - 50, before[0].top - 50, 1500, 900);
  equal(await pointer.of('IsUncovered', 'b'), 'False', 'd covers it');
  await pointer.show('a', 'minimised');
  await pointer.becomes('b', 'minimised');
  await pointer.show('b', '');
  await pointer.becomes('a', '');
  await sleep(500);
  deepEqual(await both(pointer, 'a', 'b'), before, 'the two are back where they were');
  equal(await pointer.of('IsInFront', 'b'), 'True', 'the one that was asked for has the keys');
  for (const app of ['a', 'b']) {
    equal(await pointer.of('IsUncovered', app), 'True', `${app} is in front of d`);
  }
  await pointer.show('a', 'maximised');
  deepEqual(await pointer.seen('b'), before[1], 'b stays where it is');
  await pointer.show('a', '');
  await pointer.show('d', 'minimised');
  await sleep(700);
  await pointer.drag('a', 'title', -60, 40);
  await together(pointer, 'a', 'b', [-60, 40], before);
  console.log('a group minimises and comes back as one');
}

/**
 * With Ctrl held, a window goes alone, meets nothing, and is alone from then on.
 * @param {Pointer} pointer
 * @param {number} unit
 */
async function free(pointer, unit) {
  const [a, b] = await both(pointer, 'a', 'b');
  const freed = await pointer.drag('b', 'title', 6, 5, 'ctrl');
  deepEqual([freed.left, freed.top], [b.left + 6, b.top + 5], 'b meets nothing');
  deepEqual(await pointer.seen('a'), a, 'a stays');
  await pointer.drag('a', 'title', 0, 100 * unit);
  deepEqual(await pointer.seen('b'), freed, 'b is not of the group any more');
  console.log('Ctrl takes a window out');
}

/**
 * Eight windows move as one, with no gap between them on the way, and soon enough for each picture.
 * @param {Pointer} pointer
 * @param {number} unit
 */
async function eight(pointer, unit) {
  const [width, height] = [Math.round(210 * unit), Math.round(220 * unit)];
  for (const app of APPS) await pointer.show(app, '');
  for (const [at, app] of APPS.entries()) {
    const [column, line] = [at % 4, Math.floor(at / 4)];
    await pointer.put(app, 60 + column * width, 60 + line * height, width, height);
  }
  await sleep(700);
  // Each joins as the user lets go of it, after as much as the system takes for a drag.
  for (const app of APPS.slice(1)) await pointer.drag(app, 'title', 8, 6);
  await grid(pointer);
  // Of the first row of windows, below their titles.
  const row = 60 + Math.round(height * 0.75);
  const [, still] = await watch(pointer, 0, row, 300);
  const [pictures, moving] = await watch(pointer, 800, row, 4_000);
  ok(pictures > 100, 'enough pictures');
  ok(moving - still <= 2, `${String(moving - still)} px apart`);
  const { count, longest } = drags();
  ok(count > 0, 'the log has the drags of the eight windows');
  // Most of a step is the system's own work, which moves the windows.
  ok(longest < PICTURE, `a step took ${longest.toFixed(1)} ms`);
  console.log(
    `eight windows moved as one in ${String(pictures)} pictures, and took ${longest.toFixed(1)} ms at most in ${String(count)} steps`,
  );
}

/**
 * Has the group move by `across` and back over `ms`, and answers how many pictures it took of the
 * `row` of the screen, and the most pixels between two windows in any.
 * @param {Pointer} pointer
 * @param {number} across
 * @param {number} row
 * @param {number} ms
 * @returns {Promise<[number, number]>}
 */
async function watch(pointer, across, row, ms) {
  const said = await pointer.of('Watch', 'a', across, row, ms, ...COLOURS);
  const [pictures = 0, apart = 0, fewest = 0] = said.split(' ').map(Number);
  equal(fewest, 4, 'each picture has the four windows of the row');
  return [pictures, apart];
}

/** How many steps the drags of the eight windows took, by the runtime's log, and the longest in ms. */
function drags() {
  const found = [
    ...readFileSync(LOG, 'utf8').matchAll(
      /a drag ended windows=(\d+) steps=(\d+) longest_ms=([\d.]+)/g,
    ),
  ].filter(([, of]) => Number(of) === APPS.length);
  return {
    count: found.reduce((sum, [, , steps]) => sum + Number(steps), 0),
    longest: Math.max(...found.map(([, , , ms]) => Number(ms))),
  };
}

/**
 * A group that goes to a screen of another scale has no gap there, nor once it is back.
 * @param {Pointer} pointer
 * @param {number} unit
 */
async function across(pointer, unit) {
  const [left = Number.NaN, top = Number.NaN] = (await pointer.ask('Second'))
    .split(' ')
    .map(Number);
  if (Number.isNaN(top)) {
    notRun('windows', 'There is one screen, so no group went to another.');
    return;
  }
  const from = await pointer.seen('a');
  const [by, down] = [left + 100 - from.left, top + 100 - from.top];
  await pointer.drag('a', 'title', by, down);
  const there = await pointer.scale('a');
  if (there === unit) notRun('windows', 'Both screens have the same scale.');
  await grid(pointer);
  await pointer.drag('a', 'title', -by, -down);
  equal(await pointer.scale('a'), unit, 'the group is back');
  await grid(pointer);
  console.log(`a group went from ${String(unit * 100)}% to ${String(there * 100)}% and back`);
  await between(pointer, left);
}

/**
 * A group that lies across the two screens keeps its size as the user drags it on by a window that is on
 * the other one.
 * @param {Pointer} pointer
 * @param {number} edge where the second screen begins, if it is to the right of the first
 */
async function between(pointer, edge) {
  const from = await pointer.seen('a');
  const [width, height] = [from.right - from.left, from.bottom - from.top];
  const by = edge - Math.round(1.9 * width) - from.left;
  if (by < 0) {
    notRun('windows', 'The second screen is not to the right, so no group lay across the two.');
    return;
  }
  await pointer.drag('a', 'title', by, 0);
  await grid(pointer);
  await pointer.drag('d', 'title', -by, 0);
  await grid(pointer);
  const now = await pointer.seen('a');
  deepEqual(
    [now.right - now.left, now.bottom - now.top],
    [width, height],
    'it did not scale twice',
  );
  console.log('a group across two screens keeps its size');
}

/**
 * After the desk ends and starts again, the windows are where they were, and still one group.
 * @param {Pointer} pointer
 * @param {number} port
 */
async function second(pointer, port) {
  await opened(port);
  await grid(pointer);
  const before = await both(pointer, 'a', 'h');
  await pointer.drag('a', 'title', 90, 70);
  await together(pointer, 'a', 'h', [90, 70], before);
  console.log('the group comes back as the desk starts');
  await workspace(pointer, port);
  await byKeyboard(pointer);
}

/**
 * On a desk whose windows do not snap, each moves alone and meets nothing, and as machine policy locks
 * that, no user changes it.
 * @param {Pointer} pointer
 * @param {number} port
 */
async function off(pointer, port) {
  await opened(port);
  await settled(pointer);
  const [a, b] = await both(pointer, 'a', 'b');
  const moved = await pointer.drag('a', 'title', 7, 6);
  deepEqual([moved.left, moved.top], [a.left + 7, a.top + 6], 'a meets nothing');
  deepEqual(await pointer.seen('b'), b, 'b stays');
  const page = await openApp(port, 'app-a.localhost');
  await rejects(
    call(page, 'set_any_setting', { setting: SNAP, value: true }),
    /machine policy locks/,
  );
  await pointer.drag('a', 'title', -4, -3);
  deepEqual(await pointer.seen('b'), b, 'b still stays');
  console.log('windows that do not snap move alone, and policy keeps it so');
}
