// @vitest-environment happy-dom
import type { DesktopAgent } from '@finos/fdc3-standard';
import { createStrings } from '@qordia/i18n';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { createContext } from './context';
import { audit, fakePage } from './page.fixture';

const bar = { x: 0, y: 248, width: 200, height: 52 };
const placed = { position: { x: 0, y: 100 }, size: { width: 800, height: 300 }, parts: [bar] };
const names = (calls: [string, unknown][]) => calls.map(([name]) => name);

/** A module's window, and what its page asked of a runtime that `waits` for it to draw. */
function windowOn(waits: boolean | Error, cut = true) {
  const answer = waits instanceof Error ? waits : { cut, waits };
  const { connection, calls } = fakePage({ place_window: answer });
  const { window } = createContext(
    audit,
    connection,
    {} as DesktopAgent,
    createStrings(['en'], {}, {}),
  );
  return { window, calls };
}

let frames: FrameRequestCallback[] = [];

/** Draws the next frame of the page, as high as `height`. */
async function draw(height: number): Promise<void> {
  vi.stubGlobal('innerHeight', height);
  frames.shift()?.(0);
  await vi.advanceTimersByTimeAsync(0);
}

beforeEach(() => {
  vi.useFakeTimers();
  frames = [];
  vi.stubGlobal('innerHeight', 52);
  vi.stubGlobal('requestAnimationFrame', (drawn: FrameRequestCallback) => frames.push(drawn));
  vi.stubGlobal('cancelAnimationFrame', () => (frames = []));
});
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe('a module that places its window and the parts of it', () => {
  it('says that it has drawn at the third frame of its new size', async () => {
    const { window, calls } = windowOn(true);
    const third = { x: 0.4, y: 247.6, width: 199.6, height: 52 };
    const done = window.setBounds({ ...placed, parts: [third] });
    await vi.advanceTimersByTimeAsync(0);
    for (const height of [52, 52, 300, 300]) {
      await draw(height);
      expect(names(calls)).toEqual(['place_window']);
    }
    await draw(300);
    expect(await done, 'only its parts show').toBe(true);
    expect(calls).toEqual([
      ['place_window', placed],
      ['settle_window', undefined],
    ]);
    expect([frames.length, vi.getTimerCount()]).toEqual([0, 0]);
  });

  it('says so after a while if it gets no new size, and places nothing else before', async () => {
    const { window, calls } = windowOn(true);
    const first = window.setBounds(placed);
    const second = window.setBounds(placed);
    await vi.advanceTimersByTimeAsync(249);
    expect(names(calls)).toEqual(['place_window']);
    await vi.advanceTimersByTimeAsync(1);
    await first;
    expect(names(calls)).toEqual(['place_window', 'settle_window', 'place_window']);
    await vi.advanceTimersByTimeAsync(250);
    await second;
    expect([frames.length, vi.getTimerCount()]).toEqual([0, 0]);
  });

  it('waits for nothing if the runtime does not', async () => {
    const { window, calls } = windowOn(false, false);
    expect(await window.setBounds(placed), 'all of it shows').toBe(false);
    expect([names(calls), frames.length]).toEqual([['place_window'], 0]);
  });
});

describe('a module that places its window more than once', () => {
  it('moves its window without parts only after it has placed it with them', async () => {
    const { window, calls } = windowOn(true);
    void window.setBounds(placed);
    const moved = window.setBounds({ position: { x: 5, y: 5 }, size: placed.size });
    await vi.advanceTimersByTimeAsync(250);
    expect(await moved).toBe(false);
    const order = ['place_window', 'settle_window', 'move_window', 'resize_window'];
    expect(names(calls)).toEqual(order);
  });

  it('takes parts that are undefined for none given', async () => {
    const { window, calls } = windowOn(true);
    await window.setBounds({ ...placed, parts: undefined });
    expect(names(calls)).toEqual(['move_window', 'resize_window']);
  });

  it('places its window again after a time that failed', async () => {
    const gone = new Error('the window is gone');
    const { window, calls } = windowOn(gone);
    const first = window.setBounds(placed);
    const second = window.setBounds(placed);
    await expect(first).rejects.toBe(gone);
    await expect(second).rejects.toBe(gone);
    expect(names(calls)).toEqual(['place_window', 'place_window']);
  });
});
