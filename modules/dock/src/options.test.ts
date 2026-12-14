// @vitest-environment happy-dom
import type { Monitor } from '@qordia/module';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { cleanUp } from './desk.fixture';
import { HIDE_AFTER } from './hide';
import { along, floating, parked } from './place';
import { shownAgain, watchedEdge } from './watched.fixture';

afterEach(cleanUp);

const area = { x: 0, y: 0, width: 1920, height: 1080 };
/** The test desk's one monitor, with no taskbar. */
const main: Monitor = { name: 'main', area, work: area, dpi: 96 };
/** Long enough for the dock to hide after the pointer left. */
const hides = { timeout: HIDE_AFTER * 4 };

describe("the dock's geometry", () => {
  it('lies along an edge, floats inside the work area, and hides beyond an outer edge only', () => {
    expect(along(main, 'right', 60)).toEqual({
      position: { x: 1860, y: 0 },
      size: { width: 60, height: 1080 },
    });
    expect(floating(main, undefined, 52)).toEqual({
      position: { x: 660, y: 12 },
      size: { width: 600, height: 52 },
    });
    expect(floating(main, { x: 1800, y: -40 }, 52).position).toEqual({ x: 1320, y: 0 });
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
});

describe("the dock's size and edge", () => {
  it('lies along the right edge at the size its setting names, and keeps that edge', async () => {
    const { reserved, placed, context } = await watchedEdge({ now: false });
    await context.settings.set('size', 'large');
    await context.settings.set('position', 'right');
    await context.settings.set('reserve', true);

    await vi.waitFor(() => {
      expect(reserved.at(-1)).toEqual({ edge: 'right', thickness: 60 });
      expect(placed.at(-1)).toEqual({
        position: { x: 1860, y: 0 },
        size: { width: 60, height: 1080 },
      });
    });
    const bar = document.querySelector('main');
    expect(bar?.classList.contains('q-dock-side')).toBe(true);
    expect(bar?.style.getPropertyValue('--dock-thick')).toBe('60px');
  });
});

describe('a floating dock', () => {
  it('floats where the user moves it by its grip, keeping no edge', async () => {
    const { reserved, placed, context } = await watchedEdge({ now: true });
    await context.settings.set('reserve', true);
    await context.settings.set('position', 'floating');
    const bar = { width: 600, height: 52 };
    await vi.waitFor(() => {
      expect(placed.at(-1)).toEqual({ position: { x: 660, y: 12 }, size: bar });
    });
    expect(reserved.at(-1)).toBeNull();
    const handle = document.querySelector<HTMLButtonElement>('.q-dock-grip');
    if (handle === null) throw new Error('the floating dock has no grip');
    const floats = () => document.querySelector('main')?.classList.contains('q-dock-floating');
    expect(floats()).toBe(true);

    handle.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true }));
    await vi.waitFor(() => {
      expect(placed.at(-1)).toEqual({ position: { x: 660, y: 28 }, size: bar });
    });
    const press = (type: string, screenX: number, screenY: number, button = 0) =>
      handle.dispatchEvent(new PointerEvent(type, { pointerId: 1, screenX, screenY, button }));
    // Only the main button drags it.
    press('pointerdown', 100, 100, 2);
    press('pointermove', 60, 140);
    press('pointerup', 60, 140);
    press('pointerdown', 100, 100);
    press('pointermove', 60, 140);
    await vi.waitFor(() => {
      expect(placed.at(-1)).toEqual({ position: { x: 620, y: 68 }, size: bar });
    });
    // It stays on its monitor, however far it is dragged.
    press('pointermove', 60, -500);
    press('pointerup', 60, -500);
    await vi.waitFor(() => {
      expect(placed.at(-1)).toEqual({ position: { x: 620, y: 0 }, size: bar });
    });
    await context.settings.set('position', 'left');
    await vi.waitFor(() => {
      expect(floats()).toBe(false);
    });
  });
});

describe('a dock that hides or leaves parts out', () => {
  it('hides beyond its edge while the pointer is away, keeping no edge, and comes back as the pointer touches it or the keyboard reaches it', async () => {
    const focused = vi.spyOn(document, 'hasFocus').mockReturnValue(false);
    const { reserved, placed, context } = await watchedEdge({ now: true });
    await context.settings.set('reserve', true);
    await context.settings.set('autoHide', true);
    await vi.waitFor(() => {
      expect(placed.at(-1)?.position).toEqual({ x: -48, y: 0 });
    }, hides);
    expect(reserved.at(-1)).toBeNull();

    document.documentElement.dispatchEvent(new PointerEvent('pointerenter'));
    await vi.waitFor(() => {
      expect(placed.at(-1)?.position).toEqual({ x: 0, y: 0 });
    });
    document.documentElement.dispatchEvent(new PointerEvent('pointerleave'));
    await vi.waitFor(() => {
      expect(placed.at(-1)?.position).toEqual({ x: -48, y: 0 });
    }, hides);
    focused.mockReturnValue(true);
    globalThis.dispatchEvent(new Event('focus'));
    await vi.waitFor(() => {
      expect(placed.at(-1)?.position).toEqual({ x: 0, y: 0 });
    });
    focused.mockReturnValue(false);
    globalThis.dispatchEvent(new Event('blur'));
    await vi.waitFor(() => {
      expect(placed.at(-1)?.position).toEqual({ x: -48, y: 0 });
    }, hides);
    // A hidden dock that moves comes out there first.
    placed.length = 0;
    await context.settings.set('position', 'top');
    await vi.waitFor(() => {
      expect(placed).toContainEqual({
        position: { x: 0, y: 0 },
        size: { width: 1920, height: 52 },
      });
    });
    await vi.waitFor(() => {
      expect(placed.at(-1)?.position).toEqual({ x: 0, y: -48 });
    }, hides);
  });

  it('leaves out the parts its settings turn off, without showing itself again', async () => {
    const { context, reserved, placed, shows } = await watchedEdge({ now: true });
    const part = (label: string) => document.querySelector<HTMLElement>(`[aria-label="${label}"]`);
    await shownAgain(context, shows);
    expect(part('Apps')?.hidden).toBe(false);
    const before = { reserved: reserved.length, placed: placed.length, shows: shows.length };

    await context.settings.set('showApps', false);
    await context.settings.set('showChannels', false);

    await vi.waitFor(() => {
      expect(part('Apps')?.hidden).toBe(true);
      expect(document.querySelector('main')?.classList.contains('q-dock-no-channels')).toBe(true);
      expect(placed.length).toBeGreaterThan(before.placed);
    });
    expect([part('Open windows')?.hidden, part('Tools')?.hidden]).toEqual([false, false]);
    // A turn that shows the dock asks for its strip first.
    expect([reserved.length, shows.length]).toEqual([before.reserved, before.shows]);
  });
});
