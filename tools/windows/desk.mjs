// The windows of the test desk, and where they are together.
import { deepEqual, ok } from 'node:assert/strict';
import { setTimeout as sleep } from 'node:timers/promises';
import { isDeepStrictEqual } from 'node:util';

import { evaluate, openApp, poll, stripOf, windows } from '../runtime/devtools.mjs';

/** @typedef {import('../runtime/devtools.mjs').Page} Page */
/** @typedef {import('./pointer.mjs').Area} Area */
/** @typedef {import('./pointer.mjs').Dot} Dot */
/** @typedef {import('./pointer.mjs').Pointer} Pointer */

export const APPS = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'];
/** The pages of windows next to each other take turns. */
export const COLOURS = /** @type {const} */ (['#1f6f54', '#c2571a']);
/** How long windows are still before the desk moves them no more, in ms. */
const STILL = 1_100;

/** The script that lists what the tabs of a strip say. */
export const TAB_TITLES =
  "[...document.querySelectorAll('.title')].map((title) => title.textContent)";

/** How high the strip of a frame is, in logical pixels. */
export const STRIP = 36;

/**
 * The page of the window of each of `apps`, once all are open.
 * @param {number} port
 * @param {string[]} [apps]
 */
export function opened(port, apps = APPS) {
  return Promise.all(apps.map((app) => openApp(port, `app-${app}.localhost`)));
}

/**
 * The page of `a`, another than `before`, and the windows that the desk lists once there are `count`: it
 * lists one a moment after its page can ask.
 * @param {number} port
 * @param {number} count
 * @param {Page} [before]
 */
export async function listed(port, count, before) {
  const a = await openApp(port, 'app-a.', new Set(before && [before.id]));
  const every = async () => {
    const all = await windows(a);
    return all.length === count ? all : undefined;
  };
  return { a, all: await poll(every, 30_000, `the desk does not have ${String(count)} windows`) };
}

/**
 * Colours the page of each of `apps`.
 * @param {number} port
 * @param {string[]} [apps]
 */
export async function paint(port, apps) {
  for (const [at, page] of (await opened(port, apps)).entries()) {
    await evaluate(
      page,
      `document.documentElement.style.background = '${COLOURS[at % 2 ? 1 : 0]}'`,
    );
  }
}

/**
 * The windows `a` and `b` have both moved by `by` from where they `were`.
 * @param {Pointer} pointer
 * @param {string} a
 * @param {string} b
 * @param {[number, number]} by
 * @param {Area[]} were
 */
export async function together(pointer, a, b, [across, down], were) {
  const moved = were.map((was) => ({
    left: was.left + across,
    top: was.top + down,
    right: was.right + across,
    bottom: was.bottom + down,
  }));
  deepEqual(await both(pointer, a, b), moved, `${a} and ${b} move as one`);
}

/**
 * What the user sees of two windows.
 * @param {Pointer} pointer
 * @param {string} a
 * @param {string} b
 * @returns {Promise<[Area, Area]>}
 */
export async function both(pointer, a, b) {
  return [await pointer.seen(a), await pointer.seen(b)];
}

/**
 * Where the tab of `app` is on the screen, at `part` of its width, in the frame that has a tab for `a`.
 * @param {{ pointer: Pointer, port: number }} desk
 * @param {string} app
 * @param {number} part
 * @returns {Promise<Dot>}
 */
export async function tabAt({ pointer, port }, app, part) {
  const strip = await stripOf(port, 'a');
  const shown = "document.querySelector('[aria-selected=true] .title').textContent";
  const front = /** @type {string} */ (await evaluate(strip, shown));
  const { left, bottom } = await pointer.seen(front);
  const unit = await pointer.scale(front);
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
 * What the user sees of the windows of `apps`, once nothing moves them any more.
 * @param {Pointer} pointer
 * @param {string[]} [apps]
 */
export function settled(pointer, apps = APPS) {
  const all = () => Promise.all(apps.map((app) => pointer.seen(app)));
  const same = async () => {
    const before = await all();
    await sleep(STILL);
    return isDeepStrictEqual(await all(), before) ? before : undefined;
  };
  return poll(same, 20_000, 'the windows were not still');
}

/**
 * Waits until the desk says that `key` of each app's window is as in `expected`, or for windows that are
 * together, that there are so many.
 * @param {Page} page
 * @param {'state' | 'snapped' | 'tabs' | 'shown' | 'focused'} key
 * @param {Record<string, string | number | boolean>} expected
 */
export async function become(page, key, expected) {
  const said = async () => {
    const all = (await windows(page)).map((window) => {
      const value = window[key];
      return [window.appId, Array.isArray(value) ? value.length : value];
    });
    return isDeepStrictEqual(Object.fromEntries(all), expected) || undefined;
  };
  await poll(said, 10_000, `${key} was not ${JSON.stringify(expected)}`);
}

/**
 * The titles of the windows of apps that showed at any moment since `Observe`, one for each window. So does
 * a frame that has no tab's title yet.
 * @param {Pointer} pointer
 */
export async function observed(pointer) {
  const titles = (await pointer.ask('Observed')).split('\t');
  return titles.filter((title) => [...APPS, 'Tauri App'].includes(title));
}

/**
 * The windows are `now` where they `were` when a workspace was saved, which holds places in logical
 * pixels.
 * @param {Area[]} now
 * @param {Area[]} were
 */
export function areBack(now, were) {
  const near = (/** @type {Area} */ a, /** @type {Area | undefined} */ b) =>
    b !== undefined && Math.abs(a.left - b.left) < 3 && Math.abs(a.top - b.top) < 3;
  ok(
    now.every((window, at) => near(window, were[at])),
    `${JSON.stringify(now)} are not where they were, ${JSON.stringify(were)}`,
  );
}

/**
 * The eight windows touch each other, to the pixel, in two rows of four, and stay so.
 * @param {Pointer} pointer
 */
export async function grid(pointer) {
  const seen = await settled(pointer);
  for (const [at, window] of seen.entries()) {
    const [right, below] = [seen[at + 1], seen[at + 4]];
    if (at % 4 < 3 && right) {
      deepEqual([right.left, right.top], [window.right, window.top], `right of ${String(at)}`);
    }
    if (below) {
      deepEqual([below.left, below.top], [window.left, window.bottom], `below ${String(at)}`);
    }
  }
}
