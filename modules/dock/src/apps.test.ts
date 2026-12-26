// @vitest-environment happy-dom
import { type ModuleContext, defineModule } from '@qordia/module';
import { createDesk } from '@qordia/testing';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { beside, buttonOf, cleanUp, desk, found, set } from './desk.fixture';
import dock from './index';

/** A desk with a dock with `settings`, which calls `calls` to open an app or focus a window. */
function calling(calls: Partial<ModuleContext['windows']> = {}, settings = {}) {
  const definition = defineModule({
    ...dock,
    activate: (ctx) => dock.activate({ ...ctx, windows: { ...ctx.windows, ...calls } }),
  });
  return createDesk(desk, { modules: [{ manifest: set(settings), definition }] });
}

afterEach(cleanUp);

describe("the dock's apps", () => {
  it('are one button each, which opens the app, and says and shows that it is open', async () => {
    const started = await calling();
    await started.connect('blotter');
    const blotter = await buttonOf('blotter', 'Blotter, open');
    expect([blotter.textContent, blotter.dataset['open']]).toEqual(['B', 'one']);
    const chart = await buttonOf('chart', 'Chart');
    expect(chart.dataset['open']).toBe('none');
    const icon = chart.querySelector('img');
    expect(icon?.getAttribute('src')).toMatch(/^https:.*\/chart\/icon\.png$/);
    chart.click();

    expect(await buttonOf('chart', 'Chart, open')).toBe(chart);
    expect(chart.querySelector('img'), 'its icon does not load again').toBe(icon);
    expect(document.querySelectorAll('.q-dock-app')).toHaveLength(2);
    expect(document.querySelector('.q-dock-swatch'), 'no channels').toBeNull();
  });

  it('show their windows beside them if they have several, with a button for another', async () => {
    const started = await calling();
    const { fdc3 } = await started.connect('blotter');
    await fdc3.joinUserChannel('fdc3.channel.2');
    await started.connect('blotter');
    const button = await buttonOf('blotter', 'Blotter, 2 windows open');
    expect([button.dataset['open'], button.getAttribute('aria-expanded')]).toEqual([
      'several',
      'false',
    ]);
    button.focus();
    button.click();
    expect(button.getAttribute('aria-expanded')).toBe('true');
    expect(document.activeElement, 'the keyboard stays on it').toBe(button);
    await vi.waitFor(() => {
      expect(beside('blotter')).toEqual([
        'Blotter, window 1: Channel 2',
        'Blotter, window 2',
        'New window of Blotter',
      ]);
    });
    expect(document.querySelector<HTMLElement>('.q-dock-badge')?.dataset['glyph']).toBe('2');

    (await found('[aria-label="New window of Blotter"]')).click();
    await buttonOf('blotter', 'Blotter, 3 windows open');
    expect(beside('blotter')).toEqual([]);
  });
});

describe("an app's windows in the dock", () => {
  it('hide again at Escape, at another press and as the user goes elsewhere', async () => {
    const started = await calling();
    await started.connect('blotter');
    const button = await buttonOf('blotter', 'Blotter, open');
    const rightClick = () => {
      const event = new MouseEvent('contextmenu', { bubbles: true, cancelable: true });
      button.dispatchEvent(event);
      expect(event.defaultPrevented).toBe(true);
    };
    for (const leave of [
      () => {
        const first = document.querySelector<HTMLElement>('.q-dock-windows .q-dock-tile');
        first?.focus();
        first?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
        expect(document.activeElement).toBe(button);
      },
      () => {
        button.click();
      },
      rightClick,
      () => window.dispatchEvent(new Event('blur')),
    ]) {
      rightClick();
      expect(beside('blotter')).toEqual(['Blotter, window 1', 'New window of Blotter']);
      leave();
      expect(beside('blotter')).toEqual([]);
    }
  });
});

describe('an app whose windows showed as the last one closed', () => {
  it('opens again without them beside its button', async () => {
    const started = await calling();
    const { fdc3 } = await started.connect('blotter');
    const button = await buttonOf('blotter', 'Blotter, open');
    button.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
    expect(beside('blotter')).toHaveLength(2);
    // Nothing answers a page whose window has closed.
    fdc3.close().catch(() => undefined);
    await buttonOf('blotter', 'Blotter');
    await started.connect('blotter');
    await buttonOf('blotter', 'Blotter, open');
    expect(beside('blotter')).toEqual([]);
  });
});

describe("the button of an app, by the dock's settings", () => {
  it('brings a window to the front', async () => {
    const focus = vi.fn().mockResolvedValue(undefined);
    const started = await calling({ focus });
    const { fdc3 } = await started.connect('blotter');
    const { instanceId } = (await fdc3.getInfo()).appMetadata;
    (await buttonOf('blotter', 'Blotter, open')).click();
    expect(focus.mock.calls).toEqual([[instanceId]]);
    await started.connect('blotter');
    (await buttonOf('blotter', 'Blotter, 2 windows open')).click();
    (await found('[aria-label="Blotter, window 1"]')).click();
    expect(focus.mock.calls).toEqual([[instanceId], [instanceId]]);
    expect(beside('blotter')).toEqual([]);
  });

  it('only opens windows where the dock shows none', async () => {
    const open = vi.fn().mockResolvedValue(undefined);
    const started = await calling({ open }, { showWindows: false });
    await started.connect('blotter');
    const button = await buttonOf('blotter', 'Blotter');
    button.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
    button.click();
    expect(open.mock.calls).toEqual([['blotter']]);
    expect([button.dataset['open'], beside('blotter')]).toEqual(['none', []]);
  });

  it('is there only while the app is open where the dock shows no others', async () => {
    const started = await calling({}, { showApps: false });
    await started.connect('chart');
    await buttonOf('chart', 'Chart, open');
    expect(document.querySelectorAll('.q-dock-app')).toHaveLength(1);
  });
});
