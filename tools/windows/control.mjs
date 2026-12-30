// The third part of `pnpm test:windows`: an app snaps, minimises, maximises, restores, hides and shows
// windows from its code.
// It needs no pointer. Windows only.
import { deepEqual, equal, rejects } from 'node:assert/strict';

import { call, evaluate, info, openApp, until, windows } from '../runtime/devtools.mjs';
import { back, kill, mark } from '../runtime/failing.mjs';
import {
  BROWSER,
  build,
  drive,
  forget,
  startingDesk,
  testApp,
  writeDesk,
} from '../runtime/launch.mjs';
import { become, both, observed, settled, together } from './desk.mjs';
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
      await hidden(pointer, a, b);
      await hiddenTab(pointer, a, b);
      await remade(pointer, port, a, b);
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
 * Whether the user sees a window titled `title`, and whether that has the keyboard.
 * @param {Pointer} pointer
 * @param {string} title
 */
async function look(pointer, title) {
  const shows = (await pointer.of('Shows', title)) === 'True';
  return { shows, front: shows && (await pointer.of('IsInFront', title)) === 'True' };
}

/**
 * The app of `page` shows the window of `instanceId`, or hides it.
 * @param {Page} page
 * @param {string} instanceId
 * @param {boolean} shown
 */
function show(page, instanceId, shown) {
  return call(page, 'show_window', { instanceId, shown });
}

/**
 * The app of `a` hides the window of `b`, which is snapped to its own and still hears of what it shares.
 * It shows again where it was, and has the keyboard only once it is to be in front.
 * @param {Pointer} pointer
 * @param {Page} a
 * @param {Page} b
 */
async function hidden(pointer, a, b) {
  const [{ instanceId: ours }, { instanceId }] = [await info(a), await info(b)];
  const channel = "fdc3.joinUserChannel('fdc3.channel.1')";
  await evaluate(
    b,
    `(async () => {
      window.heard = [];
      await fdc3.addContextListener('fdc3.instrument', ({ id }) => void heard.push(id.ticker));
      await ${channel};
    })()`,
  );
  await evaluate(a, channel);
  const were = await both(pointer, 'a', 'b');
  await call(a, 'focus_window', { instanceId: ours });

  await show(a, instanceId, false);
  await become(a, 'shown', { a: true, b: false });
  await become(a, 'snapped', { a: 0, b: 0 });
  deepEqual(await look(pointer, 'b'), { shows: false, front: false });
  await evaluate(a, "fdc3.broadcast({ type: 'fdc3.instrument', id: { ticker: 'AAPL' } })");
  await until(b, "heard.includes('AAPL')", 10_000);

  await show(a, instanceId, true);
  await pointer.becomes('b', '');
  deepEqual(await settled(pointer, ['a', 'b']), were, 'both are where they were');
  deepEqual(await look(pointer, 'b'), { shows: true, front: false });
  equal((await look(pointer, 'a')).front, true, 'the keyboard stays where it is');

  await show(a, instanceId, false);
  await call(a, 'focus_window', { instanceId });
  await pointer.becomes('b', '');
  await become(a, 'focused', { a: false, b: true });
  deepEqual(await look(pointer, 'b'), { shows: true, front: true });
}

/**
 * The window of `b` is a tab in front of that of `a`, with the keyboard. It leaves both to `a` as it hides.
 * @param {Pointer} pointer
 * @param {Page} a
 * @param {Page} b
 */
async function hiddenTab(pointer, a, b) {
  const [{ instanceId: ours }, { instanceId }] = [await info(a), await info(b)];
  await call(a, 'tab_window', { instanceId, onto: ours });
  await become(a, 'shown', { a: false, b: true });
  await call(a, 'focus_window', { instanceId });
  await become(a, 'focused', { a: false, b: true });
  const [frame] = await settled(pointer, ['b']);
  await pointer.ask('Observe', pointer.pid);
  await show(a, instanceId, false);
  await become(a, 'shown', { a: true, b: false });
  await become(a, 'tabs', { a: 0, b: 0 });
  await become(a, 'focused', { a: true, b: false });
  deepEqual(await look(pointer, 'a'), { shows: true, front: true });
  deepEqual(await settled(pointer, ['a']), [frame], 'a is where their frame was');
  const titles = await observed(pointer);
  equal(titles.filter((title) => title === 'b').length, 1, 'only as the title of their frame');
  await show(a, instanceId, true);
  await pointer.becomes('b', '');
  await become(a, 'shown', { a: true, b: true });
}

/**
 * WebView2's browser process ends while the window of `b`, which is maximised, is hidden. The one that comes
 * in its place stays so, and shows as that was.
 * @param {Pointer} pointer
 * @param {number} port
 * @param {Page} a
 * @param {Page} b
 */
async function remade(pointer, port, a, b) {
  const { instanceId } = await info(b);
  await call(a, 'maximize_window', { instanceId });
  await pointer.becomes('b', 'maximised');
  await show(a, instanceId, false);
  await become(a, 'shown', { a: true, b: false });
  const parts = ['app-a.', 'app-b.'];
  await mark(port, parts);
  await pointer.ask('Observe', pointer.pid);
  kill(ID, BROWSER);
  const [again] = await Promise.all([back(port, 'app-a.'), back(port, 'app-b.')]);
  await pointer.becomes('a', '');
  await become(again, 'shown', { a: true, b: false });
  equal((await observed(pointer)).includes('b'), false, 'it shows at no moment');
  await show(again, instanceId, true);
  await pointer.becomes('b', 'maximised');
  await become(again, 'shown', { a: true, b: true });
}
