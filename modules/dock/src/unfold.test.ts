import type { Monitor } from '@qordia/module';
import { describe, expect, it } from 'vitest';

import { keptAlong } from './place';
import { menuWidth, unfolded } from './unfold';

/** A monitor with a taskbar 40 pixels high along its bottom. */
const monitor: Monitor = {
  name: 'main',
  area: { x: 0, y: 0, width: 1920, height: 1080 },
  work: { x: 0, y: 0, width: 1920, height: 1040 },
  dpi: 96,
};
/** A floating bar of 300 by 52 with its corner at `x`, `y`. */
const bar = (x: number, y: number) => ({ x, y, width: 300, height: 52 });

describe('how wide the menu of a dock is', () => {
  it('is the bar along the top or bottom, one column along a side, and what its apps need floating', () => {
    const across = { x: 0, y: 0, width: 1920, height: 52 };
    expect(menuWidth(monitor, across, 'top', 3)).toBe(1920);
    expect(menuWidth(monitor, { ...across, width: 52, height: 1040 }, 'left', 3)).toBe(240);
    expect(menuWidth(monitor, bar(100, 12), 'floating', 1), 'no less than the bar').toBe(300);
    expect(menuWidth(monitor, bar(100, 12), 'floating', 3)).toBe(600);
    const narrow = { ...monitor, work: { ...monitor.work, width: 500 } };
    expect(menuWidth(narrow, bar(100, 12), 'floating', 3), 'no more than there is').toBe(400);
  });
});

describe('the window of a dock with its menu open', () => {
  const menu = { width: 600, height: 400 };

  it('has the menu apart from a floating bar, under it or over one with more room there', () => {
    expect(unfolded(monitor, bar(100, 12), 'floating', menu)).toEqual({
      placed: {
        position: { x: 100, y: 12 },
        size: { width: 600, height: 460 },
        parts: [
          { x: 0, y: 0, width: 300, height: 52 },
          { x: 0, y: 60, width: 600, height: 400 },
        ],
      },
      side: 'below',
      ends: false,
    });
    expect(unfolded(monitor, bar(100, 900), 'floating', menu)).toEqual({
      placed: {
        position: { x: 100, y: 492 },
        size: { width: 600, height: 460 },
        parts: [
          { x: 0, y: 408, width: 300, height: 52 },
          { x: 0, y: 0, width: 600, height: 400 },
        ],
      },
      side: 'above',
      ends: false,
    });
  });

  it('reaches left of a floating bar near the right, whose end stays where it is', () => {
    const { placed, ends } = unfolded(monitor, bar(1600, 12), 'floating', menu);
    expect([placed.position, placed.parts[0]?.x, ends]).toEqual([{ x: 1300, y: 12 }, 300, true]);
  });

  it('leaves the bar on the same pixels of the screen at every scale', () => {
    const odd = { x: 1741, y: 901, width: 116, height: 52 };
    for (const scale of [1, 1.25, 1.5, 1.75, 2]) {
      const width = menuWidth(monitor, odd, 'floating', 2);
      const { placed } = unfolded(monitor, odd, 'floating', { width, height: 285 });
      const [part] = placed.parts;
      const at = (window: number, inside = 0) => Math.round(window * scale) + inside * scale;
      expect(
        [at(placed.position.x, part?.x), at(placed.position.y, part?.y)],
        String(scale),
      ).toEqual([at(odd.x), at(odd.y)]);
    }
  });

  it('is as high as the room there is, and the menu scrolls', () => {
    const { placed } = unfolded(monitor, bar(100, 300), 'floating', { width: 600, height: 2000 });
    expect(placed.size).toEqual({ width: 600, height: 740 });
    const across = { x: 0, y: 988, width: 1920, height: 52 };
    const tall = unfolded(monitor, across, 'bottom', { width: 1920, height: 2000 });
    expect(tall.placed.size.height, 'six tenths of the work area').toBe(52 + 624);
  });
});

describe('the window of a dock along an edge with its menu open', () => {
  it.each([
    ['top', { x: 0, y: -52 }, { x: 0, y: -52 }, { width: 1920, height: 352 }, 'below'],
    ['bottom', { x: 0, y: 1040 }, { x: 0, y: 740 }, { width: 1920, height: 352 }, 'above'],
    ['left', { x: -52, y: 0 }, { x: -52, y: 0 }, { width: 292, height: 1040 }, 'right'],
    ['right', { x: 1920, y: 0 }, { x: 1680, y: 0 }, { width: 292, height: 1040 }, 'left'],
  ] as const)('goes away from the strip kept along the %s', (edge, strip, corner, size, side) => {
    const kept = keptAlong(monitor, edge, 52);
    expect(kept.position).toEqual(strip);
    const rect = { ...kept.position, ...kept.size };
    const width = menuWidth(monitor, rect, edge, 3);
    const open = unfolded(monitor, rect, edge, { width, height: 300 });
    expect(open).toMatchObject({ placed: { position: corner, size }, side, ends: false });
    expect(open.placed.parts, 'no gap').toEqual([]);
  });
});
