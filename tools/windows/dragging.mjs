// The sixth part of `pnpm test:windows`: the pointer takes tabs along their strip and out of it, and drops
// windows on the title bars and strips of others. It takes the mouse for two minutes, so leave that alone, and
// it runs only where the desktop shows. Windows only.
import { deepEqual, equal, ok } from 'node:assert/strict';

import { call, evaluate, info, openApp, pages, poll } from '../runtime/devtools.mjs';
import {
  build,
  drive,
  forget,
  notRun,
  startingDesk,
  testApp,
  writeDesk,
} from '../runtime/launch.mjs';
import { goesOn, mark } from '../runtime/failing.mjs';
import { become, settled } from './desk.mjs';
import { withPointer } from './pointer.mjs';

/** @typedef {import('../runtime/devtools.mjs').Page} Page */
/** @typedef {import('./pointer.mjs').Area} Area */
/** @typedef {import('./pointer.mjs').Dot} Dot */
/** @typedef {import('./pointer.mjs').Pointer} Pointer */

const ID = 'windows-dragging-test';
const DIR = `target/${ID}`;
const APPS = ['a', 'b', 'c', 'd'];
/** How often the pointer takes a tab out, and drops it on the strip again. */
const TIMES = 20;
/** What the tabs of a strip say. */
const TITLES = "[...document.querySelectorAll('.title')].map((title) => title.textContent).join()";

/**
 * The desk, as its test sees it: the app `a` asks for things, `ids` has each app's window, and `unit` is how
 * many pixels one is of a screen without scaling.
 */
/** @typedef {{ pointer: Pointer, port: number, a: Page, ids: Record<string, string>, unit: number }} Test */

build();
forget(ID);
const starting = startingDesk(ID, 'Windows dragging test', APPS.slice(0, 3));
const apps = [...starting.apps, testApp('d')].map((app) => ({
  ...app,
  permissions: ['apps.launch', 'windows.manage'],
}));
const desk = writeDesk(DIR, { ...starting, apps });
try {
  await drive(desk, `${DIR}/runtime.log`, async (port, pid) => {
    const a = await openApp(port, 'app-a.');
    await call(a, 'launch_app', { appId: 'd' });
    /** @type {Record<string, string>} */
    const ids = {};
    for (const app of APPS) {
      ids[app] = (await info(await openApp(port, partOf(app)))).instanceId;
    }
    await mark(port, APPS.map(partOf));
    await withPointer(pid, async (pointer) => {
      if ((await pointer.ask('Works')) === 'True') {
        await drags({ pointer, port, a, ids, unit: await pointer.scale('a') });
      } else {
        notRun(
          'windows',
          'Nothing can move the pointer here: unlock the session, or connect to it.',
        );
      }
    });
  });
} finally {
  forget(ID);
}

/** @param {Test} test */
async function drags(test) {
  await titleBars(test);
  await along(test);
  await outAndIn(test);
  await inOneGo(test);
  await takenBack(test);
  await covered(test);
  await nudged(test);
  await snapped(test);
  await frames(test);
  for (const app of APPS) await goesOn(test.port, partOf(app));
  console.log(`windows: the pointer took a tab out and back ${String(TIMES)} times`);
}

/**
 * A window becomes a tab of the one on whose title bar the user drops it, which keeps its place.
 * @param {Test} test
 */
async function titleBars(test) {
  const { pointer, a } = test;
  await layOut(test);
  const [was] = await settled(pointer, ['a']);
  await pointer.go(await titleOf(test, 'b'), await titleOf(test, 'a'));
  await become(a, 'tabs', { a: 2, b: 2, c: 0, d: 0 });
  deepEqual(await settled(pointer, ['b']), [was], 'the frame is where a was');
  // The third goes between them.
  await pointer.go(await titleOf(test, 'c'), await tabAt(test, 'b', 0.3));
  await order(test, ['a', 'c', 'b']);
}

/**
 * A tab goes where the pointer takes it in the strip.
 * @param {Test} test
 */
async function along(test) {
  const { pointer } = test;
  await pointer.go(await tabAt(test, 'a', 0.5), await tabAt(test, 'b', 0.5));
  await order(test, ['c', 'b', 'a']);
  await pointer.go(await tabAt(test, 'a', 0.5), await tabAt(test, 'c', 0.5));
  await order(test, ['a', 'c', 'b']);
  equal(await pointer.of('IsInFront', 'a'), 'True', 'the tab that moves is in front');
}

/**
 * A tab goes out of the strip as a window under the pointer, and is one again where it is dropped.
 * @param {Test} test
 */
async function outAndIn(test) {
  const { pointer, a, unit } = test;
  await marks(test);
  for (let time = 0; time < TIMES; time++) {
    const from = await tabAt(test, 'c', 0.2 + (time % 5) * 0.1);
    const to = { x: from.x + 90 * unit, y: from.y + (120 + time * 4) * unit };
    // Some as quick as a flick, and some slow.
    await pointer.go(from, to, '', 60 + (time % 4) * 120);
    await become(a, 'tabs', { a: 2, b: 2, c: 0, d: 0 });
    const [out] = await settled(pointer, ['c']);
    ok(
      out && isIn(out, to) && to.y < out.top + 40 * unit,
      `the pointer has its title bar, ${String(time)}`,
    );
    equal(await pointer.of('IsInFront', 'c'), 'True', 'it has the keyboard');
    await pointer.go(await titleOf(test, 'c'), await tabAt(test, 'b', 0.3));
    await order(test, ['a', 'c', 'b']);
  }
  const strip = await stripOf(test);
  deepEqual(await evaluate(strip, 'globalThis.marked'), ['b'], 'the strip shows the place');
  equal(await evaluate(strip, "document.querySelectorAll('.before,.after').length"), 0);
}

/**
 * The user takes a tab out and drops it on another window without letting go meanwhile.
 * @param {Test} test
 */
async function inOneGo(test) {
  const { pointer, a, ids } = test;
  await pointer.go(await tabAt(test, 'c', 0.5), await titleOf(test, 'd'));
  await become(a, 'tabs', { a: 2, b: 2, c: 2, d: 2 });
  await call(a, 'untab_window', { instanceId: ids['c'] });
  await call(a, 'tab_window', { instanceId: ids['c'], onto: ids['a'], index: 1 });
  await become(a, 'tabs', { a: 3, b: 3, c: 3, d: 0 });
}

/**
 * Escape takes back that a window goes to another.
 * @param {Test} test
 */
async function takenBack(test) {
  const { pointer, a } = test;
  const were = await settled(pointer, ['c', 'd']);
  await pointer.go(await titleOf(test, 'd'), await titleOf(test, 'c'), 'escape');
  deepEqual(await settled(pointer, ['c', 'd']), were, 'd is where it was');
  await become(a, 'tabs', { a: 3, b: 3, c: 3, d: 0 });
}

/**
 * A title bar that another window covers is none to drop on.
 * @param {Test} test
 */
async function covered(test) {
  const { pointer, a, ids } = test;
  await layOut(test);
  const at = await titleOf(test, 'a');
  await call(a, 'move_window', { instanceId: ids['b'], position: { x: 30, y: 20 } });
  await call(a, 'focus_window', { instanceId: ids['b'] });
  await pointer.go(await titleOf(test, 'c'), at);
  await settled(pointer, ['a', 'c']);
  await become(a, 'tabs', { a: 0, b: 0, c: 0, d: 0 });
}

/**
 * A window that covers another moves a little without being a tab of that: by more than it snaps, and not off
 * the title bar behind its own.
 * @param {Test} test
 */
async function nudged(test) {
  const { pointer, a, ids, unit } = test;
  await layOut(test);
  await call(a, 'move_window', { instanceId: ids['b'], position: { x: 60, y: 60 } });
  await call(a, 'focus_window', { instanceId: ids['b'] });
  const [was] = await settled(pointer, ['a']);
  const [from, by] = [await titleOf(test, 'b'), Math.round(15 * unit)];
  await pointer.go(from, { x: from.x, y: from.y + by });
  const [is] = await settled(pointer, ['b']);
  equal(is && was && is.top - was.top, by, 'it moves with the pointer');
  await become(a, 'tabs', { a: 0, b: 0, c: 0, d: 0 });
  equal(await pointer.of('IsInFront', 'b'), 'True', 'it stays in front');
}

/**
 * One of a group takes that along, and is no tab, unless Ctrl has it leave.
 * @param {Test} test
 */
async function snapped(test) {
  const { pointer, a, ids } = test;
  for (const [held, tabs] of /** @type {const} */ ([
    ['', 0],
    ['ctrl', 2],
  ])) {
    await layOut(test);
    await call(a, 'snap_window', { instanceId: ids['c'], to: ids['b'], side: 'bottom' });
    await become(a, 'snapped', { a: 0, b: 1, c: 1, d: 0 });
    await pointer.go(await titleOf(test, 'b'), await titleOf(test, 'a'), held);
    await become(a, 'tabs', { a: tabs, b: tabs, c: 0, d: 0 });
  }
  await become(a, 'snapped', { a: 0, b: 0, c: 0, d: 0 });
}

/**
 * A frame goes into another with all its tabs.
 * @param {Test} test
 */
async function frames(test) {
  const { pointer, a, ids } = test;
  await layOut(test);
  await call(a, 'tab_window', { instanceId: ids['b'], onto: ids['a'] });
  await call(a, 'tab_window', { instanceId: ids['d'], onto: ids['c'] });
  const isBehind = async () => (await pointer.of('Shows', 'c')) === 'False' || undefined;
  await poll(isBehind, 10_000, 'c has no tab behind d');
  await pointer.go(await titleOf(test, 'd'), await tabAt(test, 'b', 0.3));
  await order(test, ['a', 'c', 'd', 'b']);
  await become(a, 'shown', { a: false, b: false, c: false, d: true });
}

/**
 * Puts each window alone, clear of the others.
 * @param {Test} test
 */
async function layOut({ pointer, a, ids }) {
  const places = { a: [60, 60], b: [700, 60], c: [700, 400], d: [60, 400] };
  for (const [app, [x, y]] of Object.entries(places)) {
    const instanceId = ids[app];
    await call(a, 'untab_window', { instanceId });
    await call(a, 'unsnap_window', { instanceId });
    await call(a, 'resize_window', { instanceId, size: { width: 480, height: 220 } });
    await call(a, 'move_window', { instanceId, position: { x, y } });
  }
  await become(a, 'tabs', { a: 0, b: 0, c: 0, d: 0 });
  await settled(pointer, APPS);
}

/**
 * A part of the address of the page of `app`.
 * @param {string} app
 */
function partOf(app) {
  return `app-${app}.`;
}

/**
 * Where the user takes hold of the title bar of the window that shows `app`.
 * @param {Test} test
 * @param {string} app
 */
async function titleOf({ pointer, unit }, app) {
  const { left, top } = await pointer.seen(app);
  return { x: left + 150 * unit, y: top + 12 * unit };
}

/**
 * The page of the strip that has the tab of `a`.
 * @param {Test} test
 */
function stripOf({ port }) {
  const find = async () => {
    for (const page of (await pages(port)).filter(({ url }) => url.endsWith('/strip'))) {
      const titles = /** @type {string} */ (await evaluate(page, TITLES));
      if (titles.split(',').includes('a')) return page;
    }
    return undefined;
  };
  return poll(find, 10_000, 'no strip has a tab for a');
}

/**
 * Where the tab of `app` is on the screen, at `part` of its width.
 * @param {Test} test
 * @param {string} app
 * @param {number} part
 */
async function tabAt(test, app, part) {
  const { pointer, unit } = test;
  const strip = await stripOf(test);
  const shown = "document.querySelector('[aria-selected=true] .title').textContent";
  const { left, bottom } = await pointer.seen(/** @type {string} */ (await evaluate(strip, shown)));
  const find = `(() => {
    const tabs = [...document.querySelectorAll('[role=tab]')];
    const tab = tabs.find((tab) => tab.querySelector('.title').textContent === '${app}');
    const { left, top, width, height } = tab.getBoundingClientRect();
    return { x: left + width * ${String(part)}, y: top + height / 2 - innerHeight };
  })()`;
  const at = /** @type {Dot} */ (await evaluate(strip, find));
  return { x: left + at.x * unit, y: bottom + at.y * unit };
}

/**
 * The tabs of the frame of `a` are those of `apps`, in that order, in the desk and in the strip.
 * @param {Test} test
 * @param {string[]} apps
 */
async function order(test, apps) {
  const strip = await stripOf(test);
  const wanted = apps.map((app) => test.ids[app]).join();
  const said = async () => {
    const [desk, page] = [(await info(test.a)).tabs.join(), await evaluate(strip, TITLES)];
    return (desk === wanted && page === apps.join()) || undefined;
  };
  await poll(said, 10_000, `the tabs were not ${apps.join()}`);
}

/**
 * Has the strip note before or after which tabs it shows that a window would land.
 * @param {Test} test
 */
async function marks(test) {
  await evaluate(
    await stripOf(test),
    `globalThis.marked = [];
    void new MutationObserver(() => {
      const title = document.querySelector('.before .title, .after .title')?.textContent;
      if (title !== undefined && !marked.includes(title)) marked.push(title);
    }).observe(document, { subtree: true, attributeFilter: ['class'] })`,
  );
}

/**
 * @param {Area} area
 * @param {Dot} dot
 */
function isIn({ left, top, right, bottom }, { x, y }) {
  return left <= x && x < right && top <= y && y < bottom;
}
