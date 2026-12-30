// The fourth part of `pnpm test:windows`: windows share a frame as tabs, by an app's code and from the
// keyboard. It types, so leave the keyboard alone. Windows only.
import { deepEqual, equal, ok } from 'node:assert/strict';
import { setTimeout as sleep } from 'node:timers/promises';

import {
  call,
  evaluate,
  info,
  openApp,
  page as pageAt,
  poll,
  stripOf,
  strips,
  until,
  windows,
} from '../runtime/devtools.mjs';
import {
  build,
  drive,
  forget,
  notRun,
  startingDesk,
  testApp,
  writeDesk,
} from '../runtime/launch.mjs';
import { STRIP, become, observed, opened, settled, together } from './desk.mjs';
import { withPointer } from './pointer.mjs';

/** @typedef {import('../runtime/devtools.mjs').Page} Page */
/** @typedef {import('../runtime/devtools.mjs').WindowInfo} WindowInfo */
/** @typedef {import('./pointer.mjs').Pointer} Pointer */

const ID = 'windows-tabs-test';
const DIR = `target/${ID}`;
const SIZE = { width: 500, height: 300 };

/** The desk, as its test sees it. */
/** @typedef {{ pointer: Pointer, port: number, a: Page, b: Page, c: Page, ids: string[] }} Test */

build();
forget(ID);
const starting = startingDesk(ID, 'Windows tabs test', ['a', 'b', 'c']);
const permissions = ['apps.launch', 'windows.manage'];
const apps = [...starting.apps, testApp('d')].map((app) => ({ ...app, permissions }));
const desk = writeDesk(
  DIR,
  { ...starting, apps },
  '<!doctype html><title>Test</title><input autofocus />',
);
try {
  await drive(desk, `${DIR}/runtime.log`, async (port, pid) => {
    const [a, b, c] = /** @type {[Page, Page, Page]} */ (await opened(port, ['a', 'b', 'c']));
    /** @type {string[]} */
    const ids = [];
    for (const page of [a, b, c]) {
      ids.push((await info(page)).instanceId);
      // Goes with the page if that loads again.
      await evaluate(page, 'globalThis.stays = true');
    }
    await withPointer(pid, async (pointer) => {
      const test = { pointer, port, a, b, c, ids };
      await waits(test);
      await joins(test);
      await switches(test);
      await keys(test);
      await states(test);
      await scales(test);
      await groups(test);
      await parts(test);
      await closes(test);
    });
  });
  console.log('windows: tabs do as an app and the keyboard say');
} finally {
  forget(ID);
}

/**
 * The desk keeps one window more than its apps have, which nobody sees, and it made that only once the pages
 * of the apps had loaded.
 * @param {Test} test
 */
async function waits({ pointer, port, a, b, c }) {
  const strip = await pageAt(port, '/strip', 10_000);
  const start = 'performance.timeOrigin';
  const made = Number(await evaluate(strip, start));
  for (const page of [a, b, c]) {
    const loaded = `${start} + performance.getEntriesByType('navigation')[0].loadEventEnd`;
    ok(Number(await evaluate(page, loaded)) < made, 'it waited until the apps had loaded');
  }
  equal((await strips(port)).length, 1, 'there is one');
  await pointer.ask('Observe', pointer.pid);
  deepEqual(await observed(pointer), ['a', 'b', 'c'], 'it does not show');
}

/**
 * Two windows share the frame that takes the place of the first, and a third goes between them.
 * @param {Test} test
 */
async function joins({ pointer, port, a, b, c, ids: [ours = '', second = '', third = ''] }) {
  await call(a, 'resize_window', { instanceId: ours, size: SIZE });
  await call(a, 'move_window', { instanceId: ours, position: { x: 60, y: 60 } });
  const [was] = await settled(pointer, ['a']);
  await call(a, 'tab_window', { instanceId: second, onto: ours });
  await become(a, 'tabs', { a: 2, b: 2, c: 0 });
  await become(a, 'shown', { a: false, b: true, c: true });
  deepEqual(await settled(pointer, ['b']), [was], 'the frame is where the window was');
  equal(await pointer.of('Shows', 'a'), 'False', 'no window shows for a tab behind');
  await call(a, 'tab_window', { instanceId: third, onto: ours, index: 1 });
  await become(a, 'shown', { a: false, b: false, c: true });
  const order = [ours, third, second];
  for (const window of await windows(a)) {
    deepEqual(window.tabs, order, `the tabs of ${window.appId}`);
    deepEqual(window.size, { ...SIZE, height: SIZE.height - STRIP }, 'each has the room below');
  }
  const strip = await stripOf(port, 'a');
  await until(strip, "document.querySelectorAll('[role=tab]').length === 3", 10_000);
  const titles = "[...document.querySelectorAll('.title')].map((title) => title.textContent)";
  deepEqual(await evaluate(strip, titles), ['a', 'c', 'b']);
  const size = await evaluate(c, '[innerWidth, innerHeight]');
  deepEqual(size, [SIZE.width, SIZE.height - STRIP]);
  await stay({ a, b, c });
}

/**
 * The page, the app and the window of each tab.
 * @param {Test} test
 * @returns {[Page, string, string][]}
 */
function tabsOf({ a, b, c, ids: [ours = '', second = '', third = ''] }) {
  return [
    [a, 'a', ours],
    [b, 'b', second],
    [c, 'c', third],
  ];
}

/**
 * Each page shows once its tab is in front, and only then.
 * @param {Test} test
 */
async function switches(test) {
  const { pointer, a } = test;
  const pages = tabsOf(test);
  for (const [page, app, instanceId] of pages) {
    await call(a, 'focus_window', { instanceId });
    await inFront(pointer, page, app);
    for (const [other] of pages.filter(([it]) => it !== page)) {
      await until(other, "document.visibilityState === 'hidden'", 10_000);
    }
  }
}

/**
 * The user goes between the tabs, changes their order and takes one out, by the keyboard alone. They are a,
 * c and b, with c in front, before and after.
 * @param {Test} test
 */
async function keys({ pointer, port, a, b, c, ids: [ours, second, third] }) {
  const order = async (
    /** @type {(string | undefined)[]} */ expected,
    /** @type {string} */ why,
  ) => {
    const said = async () => (await info(a)).tabs.join() === expected.join() || undefined;
    await poll(said, 10_000, why);
  };
  await pointer.type('c', 'ctrl tab');
  await inFront(pointer, b, 'b');
  await pointer.type('b', 'ctrl tab');
  await inFront(pointer, a, 'a');
  await pointer.type('a', 'ctrl shift tab');
  await inFront(pointer, b, 'b');
  await pointer.type('b', 'ctrl 2');
  await inFront(pointer, c, 'c');

  const strip = await stripOf(port, 'a');
  await pointer.type('c', 'f6');
  await until(strip, "document.hasFocus() && document.activeElement?.role === 'tab'", 10_000);
  await pointer.type('c', 'right');
  await until(b, "document.visibilityState === 'visible'", 10_000);
  ok(await evaluate(strip, 'document.hasFocus()'), 'the keyboard stays with the tabs');
  // Move left, from its menu.
  await pointer.type('b', 'shift f10', 'L');
  await order([ours, second, third], 'b did not go to the left');
  await pointer.type('b', 'shift f10', 'R');
  await order([ours, third, second], 'b did not go back');
  await pointer.type('b', 'shift f10', 'N');
  await become(a, 'tabs', { a: 2, b: 0, c: 2 });
  await inFront(pointer, b, 'b');
  // Tab with, the frame, which has the title of c, now in front there.
  await pointer.type('b', 'alt space', 'TC');
  await order([ours, third, second], 'b is no tab of a again');
  await inFront(pointer, b, 'b');
  await pointer.type('b', 'f6');
  await until(strip, 'document.hasFocus()', 10_000);
  await pointer.type('b', 'left');
  await until(c, "document.visibilityState === 'visible'", 10_000);
  await pointer.type('c', 'f6');
  await inFront(pointer, c, 'c');
  await stay({ a, b, c });
}

/**
 * What the desk does to the window of a tab, it does to its frame.
 * @param {Test} test
 */
async function states({ pointer, a, b, c, ids: [instanceId, second, third] }) {
  const [was] = await settled(pointer, ['c']);
  const press = (/** @type {string} */ what) => call(a, `${what}_window`, { instanceId });
  const every = (/** @type {string} */ state) =>
    become(a, 'state', { a: state, b: state, c: state });
  await press('maximize');
  await every('maximized');
  await pointer.becomes('c', 'maximised');
  await press('restore');
  await every('normal');
  await press('minimize');
  await every('minimized');
  await become(a, 'shown', { a: false, b: false, c: false });
  await press('restore');
  await every('normal');
  deepEqual(await settled(pointer, ['c']), [was], 'the frame is where it was');

  await evaluate(c, 'document.documentElement.requestFullscreen()', 10_000, true);
  await every('maximized');
  const isFull = 'innerWidth === screen.width && innerHeight === screen.height';
  await until(c, isFull, 10_000);
  const { width, height } = (await info(c)).size;
  ok(await evaluate(c, `innerWidth === ${String(width)} && innerHeight === ${String(height)}`));
  // One behind goes, and comes back in front.
  await call(a, 'untab_window', { instanceId: second });
  await become(a, 'tabs', { a: 2, b: 0, c: 2 });
  await become(a, 'state', { a: 'maximized', b: 'normal', c: 'maximized' });
  await until(c, isFull, 10_000);
  await call(a, 'tab_window', { instanceId: second, onto: instanceId });
  await every('normal');
  await until(b, `innerHeight === ${String(SIZE.height - STRIP)}`, 10_000);
  await call(a, 'focus_window', { instanceId: third });
  await every('maximized');
  await evaluate(c, 'document.exitFullscreen()');
  await every('normal');
  deepEqual(await settled(pointer, ['c']), [was], 'and is again');
}

/**
 * On a screen of another scale, each page has that scale, and all of the frame below the strip.
 * @param {Test} test
 */
async function scales(test) {
  const { pointer, a } = test;
  const [was, unit] = [await pointer.seen('c'), await pointer.scale('c')];
  const second = await pointer.second();
  if (second === undefined) return;
  // Neither is a whole number of logical pixels.
  await pointer.put('c', second.left + 100, second.top + 100, 901, 607);
  const there = await pointer.scale('c');
  if (there === unit) notRun('windows', 'Both screens have the same scale.');
  for (const [page, app, instanceId] of tabsOf(test)) {
    await call(a, 'focus_window', { instanceId });
    await inFront(pointer, page, app);
    const [width = 0, height = 0] = (await pointer.of('Inside', app)).split(' ').map(Number);
    const fits = `devicePixelRatio === ${String(there)} &&
      Math.round(visualViewport.width * devicePixelRatio) === ${String(width)} &&
      Math.round(visualViewport.height * devicePixelRatio) === ${String(height - STRIP * there)}`;
    await until(page, fits, 10_000);
  }
  await pointer.put('c', was.left, was.top, was.right - was.left, was.bottom - was.top);
  console.log(`a frame went from ${String(unit * 100)}% to ${String(there * 100)}% and back`);
}

/**
 * A frame is one window of a group, whichever tab is in front.
 * @param {Test} test
 */
async function groups({ pointer, a, b, ids: [ours = '', second = ''] }) {
  const args = { appId: 'd', size: SIZE, snapTo: { instanceId: ours, side: 'right' } };
  const { instanceId } = /** @type {WindowInfo} */ (await call(a, 'launch_app', args));
  await become(a, 'snapped', { a: 1, b: 1, c: 1, d: 3 });
  const were = await settled(pointer, ['c', 'd']);
  equal(were[1]?.left, were[0]?.right, 'd is right of the frame');
  await call(a, 'focus_window', { instanceId: second });
  await inFront(pointer, b, 'b');
  await call(a, 'move_window', { instanceId: second, position: { x: 90, y: 80 }, group: true });
  await settled(pointer, ['b', 'd']);
  const scale = await pointer.scale('b');
  await together(pointer, 'b', 'd', [30 * scale, 20 * scale], were);
  await call(a, 'close_window', { instanceId });
  await become(a, 'snapped', { a: 0, b: 0, c: 0 });
}

/**
 * A tab goes to a window of its own, at its own size, and a frame with one tab left is that one's window.
 * @param {Test} test
 */
async function parts({ pointer, a, b, c, ids: [ours = '', second = '', third = ''] }) {
  const [frame] = await settled(pointer, ['b']);
  await call(a, 'untab_window', { instanceId: second, position: { x: 200, y: 200 } });
  await become(a, 'tabs', { a: 2, b: 0, c: 2 });
  await until(b, "document.visibilityState === 'visible'", 10_000);
  await call(a, 'untab_window', { instanceId: third, position: { x: 260, y: 260 } });
  await become(a, 'tabs', { a: 0, b: 0, c: 0 });
  await become(a, 'shown', { a: true, b: true, c: true });
  const [first, last] = await settled(pointer, ['a', 'c']);
  deepEqual(first, frame, 'a is where the frame was');
  await call(a, 'tab_window', { instanceId: second, onto: ours });
  await become(a, 'tabs', { a: 2, b: 2, c: 0 });
  await call(a, 'tab_window', { instanceId: second, onto: third });
  await become(a, 'tabs', { a: 0, b: 2, c: 2 });
  await become(a, 'shown', { a: true, b: true, c: false });
  deepEqual(await settled(pointer, ['a', 'b']), [frame, last], 'the frame is where c was');
  await call(a, 'untab_window', { instanceId: second });
  await minimised({ a, ids: [ours, second, third] });
  await call(a, 'tab_window', { instanceId: third, onto: ours });
  await call(a, 'tab_window', { instanceId: second, onto: ours });
  await become(a, 'tabs', { a: 3, b: 3, c: 3 });
  await stay({ a, b, c });
}

/**
 * A window that is minimised with its group stays so as it becomes a frame, and so does the group.
 * @param {Pick<Test, 'a' | 'ids'>} test
 */
async function minimised({ a, ids: [ours, second, third] }) {
  await call(a, 'snap_window', { instanceId: third, to: ours, side: 'right' });
  await call(a, 'minimize_window', { instanceId: ours });
  await become(a, 'state', { a: 'minimized', b: 'normal', c: 'minimized' });
  await call(a, 'tab_window', { instanceId: second, onto: ours });
  await become(a, 'tabs', { a: 2, b: 2, c: 0 });
  await sleep(1000);
  await become(a, 'state', { a: 'minimized', b: 'minimized', c: 'minimized' });
  await call(a, 'restore_window', { instanceId: ours });
  await become(a, 'state', { a: 'normal', b: 'normal', c: 'normal' });
  await call(a, 'unsnap_window', { instanceId: third });
}

/**
 * A window opens as a tab. What shows once one closes is the tab beside it, and closing the frame closes
 * all of them.
 * @param {Test} test
 */
async function closes({ pointer, port, a, b, c, ids: [ours] }) {
  await call(a, 'launch_app', { appId: 'd', tabWith: ours });
  await become(a, 'tabs', { a: 4, b: 4, c: 4, d: 4 });
  const d = await openApp(port, 'app-d.');
  await inFront(pointer, d, 'd');
  // Its answer goes with the page.
  await evaluate(d, 'void setTimeout(() => window.close())');
  await become(a, 'tabs', { a: 3, b: 3, c: 3 });
  await inFront(pointer, b, 'b');
  await pointer.type('b', 'f6');
  const strip = await stripOf(port, 'a');
  await until(strip, 'document.hasFocus()', 10_000);
  await pointer.type('b', 'delete');
  await become(a, 'tabs', { a: 2, c: 2 });
  await stay({ a, c });
  const other = await call(a, 'launch_app', { appId: 'd' });
  ok(other, 'one stays');
  const stays = await openApp(port, 'app-d.', new Set([d.id]));
  await call(a, 'focus_window', { instanceId: ours });
  await inFront(pointer, a, 'a');
  await pointer.type('a', 'alt f4');
  await become(stays, 'tabs', { d: 0 });
}

/**
 * The tab of `app`, whose page is `page`, is in front, and its page has the keyboard.
 * @param {Pointer} pointer
 * @param {Page} page
 * @param {string} app
 */
async function inFront(pointer, page, app) {
  await until(page, "document.visibilityState === 'visible' && document.hasFocus()", 10_000);
  await pointer.becomes(app, '');
  const says = async () => {
    const { focused, shown } = await info(page);
    return (focused && shown) || undefined;
  };
  await poll(says, 10_000, `${app} did not have the keyboard`);
}

/**
 * None of `pages` was loaded again.
 * @param {Record<string, Page>} pages
 */
async function stay(pages) {
  for (const [app, page] of Object.entries(pages)) {
    equal(await evaluate(page, 'globalThis.stays'), true, `${app} was loaded again`);
  }
}
