// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from 'vitest';

import { type ModeVariables, preview } from './frame';
import { SCENES } from './scenes';

const PURPLE = '#4a148c';
const themes: ModeVariables = { dark: { '--q-color-surface': PURPLE } };

/** What shows each scene's module, in its state. */
const SHOWN: Readonly<Record<string, string>> = {
  dock: 'main.q-dock-floating [data-app="chart"] > .q-dock-tile',
  'dock-side': 'main.q-dock-side [data-app="blotter"] > .q-dock-tile',
  launcher: '.q-launcher-search',
  notifications: 'main > .q-toast + .q-toast button',
  history: '.q-history:not([hidden]) li + li',
  resolver: '.q-pick-list button',
  settings: '[data-id="acme.alerts.sound"]',
  inspector: 'details',
};

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
  document.body.replaceChildren();
  document.adoptedStyleSheets = [];
  Reflect.deleteProperty(globalThis, 'fdc3');
  Reflect.deleteProperty(globalThis, '__QORDIA__');
});

describe('a frame of the theme preview', () => {
  it.each(SCENES.map(({ id }) => id))('shows the %s scene in the theme', async (id) => {
    await preview(`?scene=${id}&mode=dark`, () => Promise.resolve(themes));
    expect(document.body.textContent).not.toMatch(/^The preview failed/);
    await vi.waitFor(() => {
      expect(document.querySelector(SHOWN[id] ?? 'none')).not.toBeNull();
    });
    // Another frame takes the focus, and the scene stays.
    window.dispatchEvent(new Event('blur'));
    expect(document.querySelector(SHOWN[id] ?? 'none')).not.toBeNull();
    const root = getComputedStyle(document.documentElement);
    expect(root.getPropertyValue('--q-color-surface').trim()).toBe(PURPLE);
  });

  it('keeps the toasts as the user looks', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'], shouldAdvanceTime: true });
    await preview('?scene=notifications&mode=light', () => Promise.resolve(themes));
    const toasts = () => document.querySelectorAll('main > .q-toast');
    await vi.waitFor(() => {
      expect(toasts()).toHaveLength(2);
    });
    vi.advanceTimersByTime(60_000);
    expect(toasts()).toHaveLength(2);
  });

  it("shows the frame its address names, in the theme's values the server gives", async () => {
    history.replaceState(null, '', '/frame.html?scene=launcher&mode=dark');
    const served = vi.fn(() => Promise.resolve(new Response(JSON.stringify(themes))));
    vi.stubGlobal('fetch', served);
    await import('./page');
    await vi.waitFor(() => {
      expect(document.querySelector(SHOWN['launcher'] ?? 'none')).not.toBeNull();
    });
    expect(served).toHaveBeenCalledWith('/theme.json');
  });

  it('says why, on the page, when it cannot show the frame', async () => {
    await preview('?scene=dock&mode=dim', () => Promise.resolve(themes));
    expect(document.body.textContent).toBe(
      'The preview failed: there is no scene or mode for ?scene=dock&mode=dim',
    );
    await preview('?scene=splash&mode=dark', () => Promise.resolve(themes));
    expect(document.body.textContent).toMatch(/no scene or mode for \?scene=splash&mode=dark$/);
    await preview('?scene=dock&mode=dark', () => Promise.reject(new Error('offline')));
    expect(document.body.textContent).toBe('The preview failed: offline');
  });
});
