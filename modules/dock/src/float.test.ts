// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import manifest from '../qordia-module.json';
import { cleanUp } from './desk.fixture';
import { shownAgain, watchedEdge } from './watched.fixture';

afterEach(cleanUp);
/** The page has no layout here, so this says how long the bar's buttons are. */
const long = (width: number) =>
  vi
    .spyOn(HTMLElement.prototype, 'getBoundingClientRect')
    .mockReturnValue(new DOMRect(0, 0, width, 52));
beforeEach(() => {
  long(600);
});

const bar = { width: 600, height: 52 };
/** Where the dock lies along the left edge. */
const left = { position: { x: 0, y: 0 }, size: { width: 52, height: 1080 } };

/** The dock's grip, which the pointer presses at 10, 26, and what moves it. */
function handle() {
  const grip = document.querySelector<HTMLButtonElement>('.q-dock-grip');
  if (grip === null) throw new Error('the dock has no grip');
  const pointer = (type: string, screenX: number, screenY: number, more: PointerEventInit = {}) => {
    const at = { clientX: 10, clientY: 26, screenX, screenY };
    grip.dispatchEvent(new PointerEvent(type, { pointerId: 1, ...at, ...more }));
  };
  const key = (name: string) => {
    grip.dispatchEvent(new KeyboardEvent('keydown', { key: name, bubbles: true }));
  };
  return { pointer, key };
}

/** The desk's monitor, and one of its size beside it that has `dpi`. */
function two(dpi: number) {
  const main = { x: 0, y: 0, width: 1920, height: 1080 };
  const beside = { ...main, x: 1920 };
  return [
    { name: 'main', area: main, work: main, dpi: 96 },
    { name: 'beside', area: beside, work: beside, dpi },
  ];
}

/** Whether the bar has the class `name`. */
const has = (name: string) => document.querySelector('main')?.classList.contains(name);

describe('a floating dock', () => {
  it('floats at first, as long as its buttons need, where the user moves it by its grip', async () => {
    const { reserved, placed, context } = await watchedEdge({ now: true }, { from: manifest });
    await context.settings.set('reserve', true);
    const at = (x: number, y: number) =>
      vi.waitFor(() => {
        expect(placed.at(-1)).toEqual({ position: { x, y }, size: bar });
      });
    await at(660, 12);
    expect([reserved.at(-1), has('q-dock-floating')]).toEqual([null, true]);
    const { pointer, key } = handle();
    key('ArrowDown');
    key('ArrowDown');
    await at(660, 44);
    // Only the main button drags it.
    pointer('pointerdown', 100, 100, { button: 2 });
    pointer('pointermove', 60, 140);
    pointer('pointerup', 60, 140);
    pointer('pointerdown', 100, 100);
    pointer('pointermove', 60, 140);
    // Another finger on the grip does nothing.
    pointer('pointerdown', 500, 500, { pointerId: 2 });
    pointer('pointermove', 600, 600, { pointerId: 2 });
    pointer('pointerup', 600, 600, { pointerId: 2 });
    await at(620, 84);
    pointer('pointerup', 60, 140);
    // A screen that changes leaves it there.
    placed.length = 0;
    globalThis.dispatchEvent(new Event('resize'));
    await context.settings.set('showTools', false);
    await at(620, 84);
    expect(await context.settings.get('position')).toBe('floating');
  });

  it('takes a press of an arrow key once, also one that comes as it moves', async () => {
    let moves = false;
    const onMonitors = () => {
      if (moves) {
        moves = false;
        handle().key('ArrowDown');
      }
    };
    const watched = { from: manifest, onMonitors };
    const { placed, shows, context } = await watchedEdge({ now: true }, watched);
    await vi.waitFor(() => {
      expect(placed.at(-1)?.position).toEqual({ x: 660, y: 12 });
    });
    moves = true;
    handle().key('ArrowDown');
    await shownAgain(context, shows);
    expect(placed.at(-1)?.position).toEqual({ x: 660, y: 44 });
  });
});

describe('a dock the user moved before', () => {
  const places = async (left: unknown) => {
    const { placed, context, desk } = await watchedEdge({ now: true }, { from: manifest, left });
    const at = (x: number, y: number) =>
      vi.waitFor(() => {
        expect(placed.at(-1)?.position).toEqual({ x, y });
      });
    return { at, context, desk };
  };

  it('shows where they left it, and keeps where they move it next', async () => {
    const { at, context } = await places({ monitor: null, x: 0.25, y: 0.5 });
    await at(480, 540);
    handle().key('ArrowDown');
    await at(480, 556);
    await vi.waitFor(async () => {
      const kept = await context.state.get('place');
      expect(kept).toEqual({ monitor: 'main', x: 0.25, y: 556 / 1080 });
    });
  });

  it('shows on the primary monitor while its own is not there', async () => {
    const { at, desk } = await places({ monitor: 'beside', x: 0.25, y: 0.5 });
    await at(480, 540);
    desk.setMonitors(two(96));
    await at(2400, 540);
  });

  it.each([['top'], [{ monitor: 'main', x: 'left', y: 0 }], [{ monitor: 'main', x: 0, y: 2 }]])(
    'shows as if they had not, when the desk kept %j',
    async (left) => {
      const { at } = await places(left);
      await at(660, 12);
    },
  );
});

describe('a dock nobody moved', () => {
  it('stays in the middle as its buttons come and go, but holds still while the user is in it', async () => {
    const focused = vi.spyOn(document, 'hasFocus').mockReturnValue(false);
    const { placed, context } = await watchedEdge({ now: true }, { from: manifest });
    const grows = async (width: number, x: number) => {
      long(width);
      await context.settings.set('showTools', width === 800);
      await vi.waitFor(() => {
        expect(placed.at(-1)).toMatchObject({ position: { x }, size: { width } });
      });
    };
    await grows(800, 560);
    await grows(700, 610);
    focused.mockReturnValue(true);
    await grows(800, 610);
    focused.mockReturnValue(false);
    await grows(700, 610);
  });

  // Another window takes the mouse with no `pointercancel`, as a dialog of the system does.
  it.each(['pointercancel', 'lostpointercapture'])('goes back there at %s', async (taken) => {
    const { placed } = await watchedEdge({ now: true }, { from: manifest });
    const { pointer } = handle();
    const at = (x: number, y: number) =>
      vi.waitFor(() => {
        expect(placed.at(-1)?.position).toEqual({ x, y });
      });
    pointer('pointerdown', 100, 100);
    pointer('pointermove', 300, 400);
    await at(860, 312);
    pointer(taken, 300, 400);
    await at(660, 12);
    // The pointer then only passes over the grip, until it presses it again.
    pointer('pointermove', 500, 500);
    pointer('pointerdown', 100, 100);
    pointer('pointermove', 110, 130);
    await at(670, 42);
  });
});

describe('a dock the user drags to an edge', () => {
  it('lies along the edge the user lets it go at, which its setting then says', async () => {
    const { placed, reserved, context } = await watchedEdge({ now: false }, { from: manifest });
    await context.settings.set('reserve', true);
    const { pointer } = handle();
    pointer('pointerdown', 670, 38);
    pointer('pointermove', 4, 500);
    await vi.waitFor(() => {
      expect(has('q-dock-lands')).toBe(true);
    });
    // It floats until then, and asks for no strip.
    expect([reserved.at(-1), has('q-dock-side')]).toEqual([null, false]);
    pointer('pointerup', 4, 500);
    await vi.waitFor(() => {
      expect(placed.at(-1)).toEqual(left);
    });
    expect(await context.settings.get('position')).toBe('left');
    expect(reserved.at(-1)).toEqual({ edge: 'left', thickness: 52 });
    expect(has('q-dock-lands')).toBe(false);
  });

  it('starts from where it is when the user takes it again before it lies along its edge', async () => {
    let goOn = false;
    const onSet = () =>
      vi.waitFor(() => {
        expect(goOn).toBe(true);
      });
    const { placed } = await watchedEdge({ now: true }, { from: manifest, onSet });
    const { pointer } = handle();
    pointer('pointerdown', 670, 38);
    pointer('pointermove', 10, 526);
    pointer('pointerup', 10, 526);
    await vi.waitFor(() => {
      expect(placed.at(-1)?.position).toEqual({ x: 0, y: 500 });
    });
    pointer('pointerdown', 10, 526);
    pointer('pointermove', 310, 626);
    goOn = true;
    await vi.waitFor(() => {
      expect(placed.at(-1)?.position).toEqual({ x: 300, y: 600 });
    });
  });
});

describe('a dock the user drags to another monitor', () => {
  it('goes to the monitor the user flicks it to, though they let go as it begins to follow', async () => {
    let letGo = false;
    const onMonitors = () => {
      if (letGo) pointer('pointerup', 2500, 300);
    };
    const from = manifest;
    const { placed, shows, context, desk } = await watchedEdge({ now: true }, { from, onMonitors });
    desk.setMonitors(two(144));
    const { pointer } = handle();
    pointer('pointerdown', 670, 38);
    pointer('pointermove', 2500, 300, { clientX: 1840, clientY: 288 });
    letGo = true;
    await shownAgain(context, shows);
    // The grip is as far from the corner there, in that monitor's larger pixels.
    expect(placed.at(-1)?.position).toEqual({ x: 2485, y: 261 });
  });
});

describe('a dock along an edge', () => {
  it('comes off the edge it keeps on that monitor, whichever one it floated on before', async () => {
    const { placed, reserved, context, desk } = await watchedEdge(
      { now: true },
      { from: manifest },
    );
    desk.setMonitors(two(96));
    await context.settings.set('reserve', true);
    const { pointer } = handle();
    pointer('pointerdown', 670, 38);
    pointer('pointermove', 2500, 300, { clientX: 1840, clientY: 288 });
    pointer('pointerup', 2500, 300);
    await vi.waitFor(() => {
      expect(placed.at(-1)?.position).toEqual({ x: 2490, y: 274 });
    });
    await context.settings.set('position', 'left');
    await vi.waitFor(() => {
      expect(reserved.at(-1)).toEqual({ edge: 'left', thickness: 52 });
    });
    pointer('pointerdown', 10, 26);
    pointer('pointermove', 310, 326);
    // The strip that the desk keeps is in its work area here.
    await vi.waitFor(() => {
      expect(placed.at(-1)?.position).toEqual({ x: 248, y: 300 });
    });
  });

  it('comes off it as it is dragged or an arrow key moves it, and not at a click', async () => {
    const { placed, reserved, context } = await watchedEdge({ now: true });
    await vi.waitFor(() => {
      expect(placed.at(-1)).toEqual(left);
    });
    const { pointer, key } = handle();
    placed.length = 0;
    pointer('pointerdown', 10, 26);
    pointer('pointermove', 12, 27);
    pointer('pointerup', 12, 27);
    expect(placed).toEqual([]);
    pointer('pointerdown', 10, 26);
    pointer('pointermove', 310, 326);
    pointer('pointerup', 310, 326);
    await vi.waitFor(async () => {
      expect(await context.settings.get('position')).toBe('floating');
      expect(placed.at(-1)).toEqual({ position: { x: 300, y: 300 }, size: bar });
    });
    await context.settings.set('position', 'left');
    await vi.waitFor(() => {
      expect(placed.at(-1)).toEqual(left);
    });
    key('ArrowRight');
    await vi.waitFor(() => {
      expect(placed.at(-1)).toEqual({ position: { x: 16, y: 0 }, size: bar });
    });
    expect(reserved.at(-1)).toBeNull();
  });
});

describe('a dock whose position machine policy locks', () => {
  it('goes back to its edge, and has no grip there', async () => {
    const locked = ['qordia.dock.position'];
    const { placed } = await watchedEdge({ now: true }, { locked });
    const { pointer } = handle();
    pointer('pointerdown', 10, 26);
    pointer('pointermove', 310, 326);
    await vi.waitFor(() => {
      expect(placed.at(-1)?.size).toEqual(bar);
    });
    pointer('pointerup', 310, 326);
    await vi.waitFor(() => {
      expect(placed.at(-1)).toEqual(left);
    });
    expect(has('q-dock-fixed')).toBe(true);
  });
});
