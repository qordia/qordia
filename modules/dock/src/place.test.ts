// @vitest-environment happy-dom
import { type Placement, defineModule } from '@qordia/module';
import { type TestDesk, createDesk } from '@qordia/testing';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { cleanUp, desk, renamed } from './desk.fixture';
import dock from './index';
import { onTheLeft, shownAgain, watchedEdge } from './watched.fixture';

afterEach(cleanUp);

describe("the dock's place", () => {
  it('lies along the edge its position setting names', async () => {
    const { placed, shows, context } = await watchedEdge({ now: true });
    const [primary] = await context.window.monitors();
    const { x, y, width, height } = primary?.work ?? { x: 0, y: 0, width: 0, height: 0 };
    const side = () => document.querySelector('main')?.classList.contains('q-dock-side');
    const last = (bounds: Placement) =>
      vi.waitFor(() => {
        expect(placed.at(-1)).toEqual(bounds);
      });

    await last({ position: { x, y }, size: { width: 52, height } });
    expect(side()).toBe(true);
    await context.settings.set('position', 'bottom');
    await last({ position: { x, y: y + height - 52 }, size: { width, height: 52 } });
    expect(side()).toBe(false);
    await context.settings.set('position', 'top');
    await last({ position: { x, y }, size: { width, height: 52 } });
    placed.length = 0;
    await context.commands.execute('qordia.dock.show');
    await last({ position: { x, y }, size: { width, height: 52 } });
    // Only its command gives it the keyboard.
    await vi.waitFor(() => {
      expect(shows.at(-1)).toEqual({ focus: true });
    });
    expect(shows.slice(0, -1)).not.toContainEqual({ focus: true });
  });

  it('does not take the keyboard later, after it failed to show as its command asked', async () => {
    let fails = false;
    const onReserve = () => {
      if (fails) {
        fails = false;
        throw new Error('no strip');
      }
    };
    const { shows, context } = await watchedEdge({ now: true }, { onReserve });
    await vi.waitFor(() => {
      expect(shows).toHaveLength(1);
    });
    fails = true;
    await context.commands.execute('qordia.dock.show');
    await vi.waitFor(() => {
      expect(fails).toBe(false);
    });
    await context.settings.set('position', 'bottom');
    await vi.waitFor(() => {
      expect(shows).toEqual([{ focus: false }, { focus: false }]);
    });
  });
});

describe("the dock's edge", () => {
  it('keeps its edge once its reserve setting is on, and places itself where the desk keeps none', async () => {
    const keeps = { now: true };
    const { reserved, placed, shows, context } = await watchedEdge(keeps);
    const { settings } = context;
    // Off by default, it gives back any strip it kept, and places itself before it shows.
    await vi.waitFor(() => {
      expect(shows).toHaveLength(1);
    });
    expect([reserved, placed.length > 0]).toEqual([[null], true]);
    placed.length = 0;
    await settings.set('reserve', true);
    await vi.waitFor(() => {
      expect(reserved.at(-1)).toEqual({ edge: 'left', thickness: 52 });
    });
    expect(placed).toEqual([]);
    // Off Windows the desk keeps no edge, so the dock places itself.
    keeps.now = false;
    await settings.set('position', 'top');
    await vi.waitFor(() => {
      expect(reserved.at(-1)).toEqual({ edge: 'top', thickness: 52 });
      expect(placed.at(-1)?.size?.height).toBe(52);
    });
  });

  it('keeps no edge when the desk does not grant it screen.reserve', async () => {
    const reserveEdge = vi.fn();
    const watched = defineModule({
      ...dock,
      activate: (ctx) => dock.activate({ ...ctx, window: { ...ctx.window, reserveEdge } }),
    });
    await createDesk(desk, {
      modules: [{ manifest: renamed('qordia.dock', ['screen.reserve']), definition: watched }],
    });
    await vi.waitFor(() => {
      expect(document.querySelector('[aria-label="Apps"]')).not.toBeNull();
    });
    expect(reserveEdge).not.toHaveBeenCalled();
  });
});

describe("the dock's edge as the screen or the monitors change", () => {
  // A screen of its own for each test, which tells of its changes, as in WebView2.
  let changeable: EventTarget;
  const changed = () => changeable.dispatchEvent(new Event('change'));
  beforeEach(() => {
    changeable = Object.assign(new EventTarget(), { onchange: null });
    vi.stubGlobal('screen', changeable);
  });

  /** One monitor at 96 dpi, with another app bar `bar` pixels deep along its left. */
  const beside = (bar: number) => {
    const area = { x: 0, y: 0, width: 2560, height: 1440 };
    return [{ name: 'wide', area, work: { ...area, x: bar, width: 2560 - bar }, dpi: 96 }];
  };

  // At once where the page hears the screen change, and on every system once the desk says the
  // monitors settled, there beside a bar 60 pixels deep, then 90.
  it.each([
    ['where the page hears it', () => changed(), 0],
    [
      'as the desk says',
      (desk: TestDesk, bar: number) => {
        desk.setMonitors(beside(bar));
      },
      60,
    ],
  ])('places itself again, without showing, %s, unless it keeps its edge', async (_, change, x) => {
    const { reserved, placed, shows, context, desk: started } = await watchedEdge({ now: true });
    await vi.waitFor(() => {
      expect(shows).toHaveLength(1);
    });
    placed.length = 0;
    change(started, 60);
    await vi.waitFor(() => {
      expect(placed.at(-1)).toMatchObject({ position: { x, y: 0 }, size: { width: 52 } });
    });
    expect(shows).toHaveLength(1);
    await context.settings.set('reserve', true);
    await vi.waitFor(() => {
      expect([reserved.at(-1), shows.length]).toEqual([{ edge: 'left', thickness: 52 }, 2]);
    });
    const asked = reserved.length;
    placed.length = 0;
    change(started, 90);
    await shownAgain(context, shows);
    // Showing it again asks for the strip again, and places it nowhere either.
    expect([reserved.length, placed]).toEqual([asked + 1, []]);
  });

  it('does not place itself beside the strip it keeps as the strip changes the screen', async () => {
    const keeping = structuredClone(onTheLeft);
    keeping.contributes.settings.reserve.default = true;
    const { reserved, placed, shows, context } = await watchedEdge(
      { now: true },
      { from: keeping, onReserve: changed },
    );
    await vi.waitFor(() => {
      expect(shows).toHaveLength(1);
    });
    await shownAgain(context, shows);
    const strip = { edge: 'left', thickness: 52 };
    expect([reserved, placed]).toEqual([[strip, strip], []]);
  });
});
