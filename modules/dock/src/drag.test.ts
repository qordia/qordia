import type { Monitor } from '@qordia/module';
import { describe, expect, it } from 'vitest';

import { type Drag, type Dragged, follow } from './drag';
import { along, edgeAt, floating, parked } from './place';

const area = { x: 0, y: 0, width: 1920, height: 1080 };
/** The primary monitor, with no taskbar. */
const main: Monitor = { name: 'main', area, work: area, dpi: 96 };
const bar = { width: 600, height: 52 };
const none = { x: 0, y: 0 };

/** A drag that took hold of the dock at `grab`. */
const held = (grab = { x: 10, y: 26 }): Drag => ({
  grab,
  pull: { moved: none, beyond: none },
  snaps: true,
  dropped: false,
});
/** A dock floating in its first place on the primary monitor. */
const afloat: Dragged = { where: 'floating', at: undefined, kept: false, here: main, size: bar };

describe("the dock's geometry", () => {
  it('lies along an edge, floats inside the work area, and hides beyond an outer edge only', () => {
    expect(along(main, 'right', 60)).toEqual({
      position: { x: 1860, y: 0 },
      size: { width: 60, height: 1080 },
    });
    expect(floating(main, undefined, bar)).toEqual({ position: { x: 660, y: 12 }, size: bar });
    const corner = { monitor: 'main', x: 1, y: 0 };
    expect(floating(main, corner, bar).position).toEqual({ x: 1320, y: 0 });
    // A bar that gets longer grows at its end while there is room.
    const middle = { monitor: 'main', x: 0.5, y: 0 };
    const starts = [600, 900, 1200].map((width) => floating(main, middle, { width, height: 52 }));
    expect(starts.map(({ position }) => position.x)).toEqual([960, 960, 720]);
    // A bar of more buttons than fit is as wide as the monitor.
    expect(floating(main, corner, { width: 2500, height: 52 })).toEqual({
      position: { x: 0, y: 0 },
      size: { width: 1920, height: 52 },
    });
    expect(parked(main, [], 'left', 52)?.position).toEqual({ x: -48, y: 0 });
    expect(parked(main, [], 'bottom', 52)?.position).toEqual({ x: 0, y: 1076 });
    const taskbar: Monitor = { ...main, work: { ...area, height: 1040 } };
    expect(parked(taskbar, [], 'bottom', 52)).toBeUndefined();
    expect(parked(taskbar, [], 'top', 52)?.position).toEqual({ x: 0, y: -48 });
    const left = { ...area, x: -1920 };
    const beside: Monitor[] = [{ name: 'left', area: left, work: left, dpi: 96 }];
    expect(parked(main, beside, 'left', 52)).toBeUndefined();
    expect(parked(main, beside, 'right', 52)?.position).toEqual({ x: 1916, y: 0 });
  });

  it('finds the edge the pointer is at: the nearest, over the taskbar too', () => {
    const taskbar: Monitor = { ...main, work: { ...area, height: 1040 } };
    expect(edgeAt(taskbar, { x: 11, y: 500 })).toBe('left');
    expect(edgeAt(taskbar, { x: 12, y: 500 })).toBeUndefined();
    expect(edgeAt(taskbar, { x: 1910, y: 5 })).toBe('top');
    expect(edgeAt(taskbar, { x: 900, y: 1070 })).toBe('bottom');
    // The grip of a dock in its first place is at no edge.
    const { position } = floating(main, undefined, bar);
    expect(edgeAt(main, position)).toBeUndefined();
  });
});

describe('a drag of the dock', () => {
  it('keeps the dock under the pointer, inside the work area, and lands at an edge', () => {
    const drag = held();
    drag.pull = { moved: { x: -40, y: 40 }, beyond: none };
    const at = follow(main, [], drag, afloat, false);
    expect(floating(main, at, bar).position).toEqual({ x: 620, y: 52 });
    expect(drag.lands).toBe(false);
    drag.pull = { moved: { x: -40, y: -500 }, beyond: none };
    const top = follow(main, [], drag, afloat, false);
    expect(floating(main, top, bar).position).toEqual({ x: 620, y: 0 });
    expect([drag.edge, drag.lands]).toEqual(['top', true]);
  });

  it('starts from the edge the dock lies along, and from the strip the desk keeps for it', () => {
    const work = { ...area, x: 52, width: 1868 };
    const beside: Monitor = { ...main, work };
    const docked: Dragged = { ...afloat, where: 'left', here: beside };
    const from = (dock: Dragged, drag = held()) => {
      follow(beside, [], drag, dock, false);
      return drag.from;
    };
    expect(from(docked)).toEqual({ x: 52, y: 0 });
    expect(from({ ...docked, kept: true })).toEqual({ x: 0, y: 0 });
    // It stays where it is let go as the desk gives the strip back, but for what the strip covered.
    const off = held();
    off.pull = { moved: { x: 300, y: 300 }, beyond: none };
    const at = follow(beside, [], off, { ...docked, kept: true }, false);
    expect([beside, main].map((on) => floating(on, at, bar).position)).toEqual([
      { x: 300, y: 300 },
      { x: 300, y: 300 },
    ]);
    // The grip of a bar whose buttons run from the right is at its right end.
    const drag = held({ x: 1900, y: 26 });
    expect(from({ ...afloat, where: 'top', here: main }, drag)).toEqual({ x: 1320, y: 0 });
  });
});

describe('a drag to a monitor of another scale', () => {
  // As WebView2 has them on a monitor at 150%, from which the one at 100% beside it looks smaller.
  const large = { x: 0, y: 0, width: 2560, height: 1440 };
  const small = { x: 2560, y: 0, width: 1280, height: 720 };
  const primary: Monitor = { name: 'large', area: large, work: large, dpi: 144 };
  const second: Monitor = { name: 'small', area: small, work: small, dpi: 96 };
  const dock: Dragged = { ...afloat, here: primary };

  it('leaves the dock where it is until the user lets go, then puts it under the pointer', () => {
    const drag = held();
    const before = follow(primary, [second], drag, dock, false);
    // The dock's corner is at 980, 12, and the pointer at 2667, 200.
    drag.pull = { moved: { x: 1730, y: 262 }, beyond: { x: 1677, y: 162 } };
    expect(follow(primary, [second], drag, dock, false)).toEqual(before);
    expect([drag.edge, drag.lands]).toEqual([undefined, true]);
    const at = follow(primary, [second], drag, dock, true);
    expect(at.monitor).toBe('small');
    // There, in its own pixels, the corner is 10, 26 from the pointer, which is at 160, 300.
    const own: Monitor = { ...second, area: { ...area }, work: { ...area } };
    expect(floating(own, at, bar).position).toEqual({ x: 151, y: 274 });
  });

  it('lands at an edge of the primary monitor from another one, and at no edge of that one', () => {
    const at = { monitor: 'small', x: 0, y: 0.5 };
    const drag = held();
    const there: Dragged = { ...dock, at, here: second };
    drag.pull = { moved: { x: 0, y: -900 }, beyond: { x: 0, y: -900 } };
    follow(primary, [second], drag, there, false);
    expect(drag.edge).toBeUndefined();
    const again = held();
    again.pull = { moved: { x: -2550, y: 0 }, beyond: { x: -2565, y: 0 } };
    follow(primary, [second], again, there, false);
    expect([again.edge, again.lands]).toEqual(['left', true]);
  });
});
