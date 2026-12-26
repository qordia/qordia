// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from 'vitest';

import { cleanUp } from './desk.fixture';
import { HIDE_AFTER } from './hide';
import { shownAgain, watchedEdge } from './watched.fixture';

afterEach(cleanUp);

/** Long enough for the dock to hide after the pointer left. */
const hides = { timeout: HIDE_AFTER * 4 };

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
