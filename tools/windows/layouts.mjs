// The eighth part of `pnpm test:windows`: tabs come back in their order, with the same one in front and their
// frame in its group, from a workspace that the user saved and after the desk quit. On a desk without tabs the
// same layout opens as windows. Windows only. `team.mjs` has a team's workspace.
import { deepEqual, equal } from 'node:assert/strict';
import { setTimeout as sleep } from 'node:timers/promises';

import { call, info, restoreWorkspace, strips, windows as all } from '../runtime/devtools.mjs';
import {
  AUTOSAVE,
  build,
  drive,
  forget,
  holdsSecrets,
  notRun,
  startingDesk,
  writeDesk,
} from '../runtime/launch.mjs';
import { areBack, become, listed, settled } from './desk.mjs';
import { withPointer } from './pointer.mjs';

/** @typedef {import('../runtime/devtools.mjs').Page} Page */
/** @typedef {import('./pointer.mjs').Area} Area */
/** @typedef {import('./pointer.mjs').Pointer} Pointer */

const ID = 'windows-layouts-test';
const DIR = `target/${ID}`;
const NAME = 'Tabs';
/** The tabs of the frame in their order, the one in front, and the window beside the frame. */
const [TABS, FRONT, BESIDE] = [['b', 'c', 'a'], 'c', 'd'];
const APPS = [...TABS, BESIDE];

build();
forget(ID);
const starting = startingDesk(ID, 'Windows layouts test', APPS);
const permissions = ['windows.manage', 'workspaces.manage'];
const manifest = {
  ...starting,
  apps: starting.apps.map((app) => ({ ...app, permissions })),
  state: { local: { autosaveSeconds: 5 } },
};
const desk = writeDesk(DIR, manifest);
/**
 * Runs `test` on the desk, with the page of `a`, once all of its apps are open.
 * @template T
 * @param {(pointer: Pointer, port: number, a: Page) => Promise<T>} test
 */
const run = (test) =>
  drive(desk, `${DIR}/runtime.log`, (port, pid) =>
    withPointer(pid, async (pointer) => test(pointer, port, (await listed(port, APPS.length)).a)),
  );
try {
  const were = await run(first);
  if (holdsSecrets()) {
    await run((pointer, _, a) => same(pointer, a, were));
    const without = { ...manifest, windows: { tabs: false } };
    writeDesk(DIR, without);
    await run((pointer, port, a) => apart(pointer, port, a, were));
  } else {
    notRun('windows', 'The desk cannot keep its layout on disk here, so it did not start again.');
  }
  console.log('windows: tabs come back as they were');
} finally {
  forget(ID);
}

/**
 * The windows as the user left them, which a workspace brings back. Answers where the frame and the window
 * beside it are.
 * @param {Pointer} pointer
 * @param {number} port
 * @param {Page} a
 */
async function first(pointer, port, a) {
  const ids = new Map((await all(a)).map(({ appId, instanceId }) => [appId, instanceId]));
  const onto = ids.get('b');
  await call(a, 'move_window', { instanceId: onto, position: { x: 120, y: 90 } });
  await call(a, 'tab_window', { instanceId: ids.get('a'), onto });
  await call(a, 'tab_window', { instanceId: ids.get(FRONT), onto, index: 1 });
  await call(a, 'snap_window', { instanceId: ids.get(BESIDE), to: onto, side: 'right' });
  await areTabs(a);
  const were = await settled(pointer, [FRONT, BESIDE]);
  await call(a, 'save_workspace', { name: NAME });

  await call(a, 'untab_window', { instanceId: ids.get(FRONT), position: { x: 300, y: 300 } });
  await call(a, 'unsnap_window', { instanceId: ids.get(BESIDE) });
  await become(a, 'tabs', { a: 2, b: 2, c: 0, d: 0 });
  await restoreWorkspace(a, NAME);
  await same(pointer, (await listed(port, APPS.length, a)).a, were);
  await sleep(AUTOSAVE);
  return were;
}

/**
 * The tabs and the window beside them are where they `were`.
 * @param {Pointer} pointer
 * @param {Page} a
 * @param {Area[]} were
 */
async function same(pointer, a, were) {
  await areTabs(a);
  await pointer.becomes(FRONT, '');
  areBack(await settled(pointer, [FRONT, BESIDE]), were);
}

/**
 * The windows share a frame as they do in the layout, with one more beside it.
 * @param {Page} a
 */
async function areTabs(a) {
  await become(a, 'tabs', { a: 3, b: 3, c: 3, d: 0 });
  await become(a, 'snapped', { a: 1, b: 1, c: 1, d: 3 });
  await become(a, 'shown', { a: false, b: false, c: true, d: true });
  const { tabs } = await info(a);
  const titles = new Map((await all(a)).map(({ instanceId, title }) => [instanceId, title]));
  deepEqual(
    tabs.map((tab) => titles.get(tab)),
    TABS,
  );
}

/**
 * On a desk without tabs, each window shows, at the corner of the frame, and no frame waits.
 * @param {Pointer} pointer
 * @param {number} port
 * @param {Page} a
 * @param {Area[]} were
 */
async function apart(pointer, port, a, were) {
  await become(a, 'tabs', { a: 0, b: 0, c: 0, d: 0 });
  await become(a, 'shown', { a: true, b: true, c: true, d: true });
  for (const window of await settled(pointer, TABS)) areBack([window], were);
  equal((await strips(port)).length, 0, 'no frame waits');
}
