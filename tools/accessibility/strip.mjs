// The second part of `pnpm test:accessibility`: the strip above the tabs of a frame, in the real runtime, in
// light, dark and a contrast theme. axe finds no problem in it, Tab stops at it once, the arrow keys go along
// its tabs, and each shows that it has the keyboard. Windows only.
import { equal } from 'node:assert/strict';

import { call, evaluate, info, sendKey, stripOf, until } from '../runtime/devtools.mjs';
import { build, drive, forget, startingDesk, writeDesk } from '../runtime/launch.mjs';
import { opened } from '../windows/desk.mjs';
import { problems } from './axe.mjs';
import { FOCUSED, emulate, walk } from './page.mjs';

/** @typedef {import('../runtime/devtools.mjs').Page} Page */

const APPS = ['a', 'b', 'c'];
const ID = 'accessibility-strip';
const DIR = `target/${ID}`;
const TABS = "[...document.querySelectorAll('[role=tab]')]";

build();
forget(ID);
const starting = startingDesk(ID, 'Strip test', APPS);
const apps = starting.apps.map((app) => ({ ...app, permissions: ['windows.manage'] }));
try {
  for (const mode of ['light', 'dark']) {
    const manifest = { ...starting, apps, theme: { mode } };
    await drive(writeDesk(DIR, manifest), `${DIR}/runtime.log`, (port) => check(port, mode));
  }
  console.log('Accessibility: no problem in the strip of a frame.');
} finally {
  forget(ID);
}

/**
 * Checks the strip of a frame with three tabs, one with a channel and one as an agent has it.
 * @param {number} port
 * @param {string} mode
 */
async function check(port, mode) {
  const [a, b, c] = /** @type {[Page, Page, Page]} */ (await opened(port, APPS));
  const { instanceId: onto } = await info(a);
  for (const page of [b, c]) {
    await call(a, 'tab_window', { instanceId: (await info(page)).instanceId, onto });
  }
  await evaluate(b, "fdc3.joinUserChannel('fdc3.channel.1')");
  const strip = await stripOf(port, 'a');
  const has = `${TABS}.length === 3 && document.querySelector('.channel:not([hidden])') !== null`;
  await until(strip, has, 10_000);
  await evaluate(strip, `void ${TABS}[0].classList.add('agent')`);
  for (const contrast of [false, true]) {
    const title = `The strip, ${mode}${contrast ? ', in a contrast theme' : ''}`;
    const emulated = await emulate(strip, contrast);
    equal((await problems(strip, title)) + (await walk(strip, title)), 0, title);
    await along(strip);
    emulated.close();
  }
}

/**
 * The right arrow goes along the tabs, from the one in front round to itself, and brings each to the front.
 * @param {Page} strip
 */
async function along(strip) {
  const titles = /** @type {string[]} */ (
    await evaluate(strip, `${TABS}.map((it) => it.textContent)`)
  );
  const front = await evaluate(strip, `${TABS}.findIndex((it) => it.ariaSelected === 'true')`);
  for (let step = 1; step <= titles.length; step += 1) {
    const arrow = { key: 'ArrowRight', code: 'ArrowRight', windowsVirtualKeyCode: 39 };
    await sendKey(strip, { type: 'keyDown', ...arrow });
    await sendKey(strip, { type: 'keyUp', ...arrow });
    const title = titles[(Number(front) + step) % titles.length];
    const has = `(({ name, shows }) => shows && name === '${String(title)}')(${FOCUSED})`;
    await until(strip, `${has} && document.activeElement.ariaSelected === 'true'`, 5_000);
  }
}
