// @vitest-environment happy-dom
import { type ModuleContext, defineModule } from '@qordia/module';
import { createDesk } from '@qordia/testing';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { beside, buttonOf, cleanUp, desk, found, rightClick, set } from './desk.fixture';
import dock from './index';

/** The desk `on`, with a dock with `settings`, which calls `calls` to open an app or focus a window. */
function calling(calls: Partial<ModuleContext['windows']> = {}, settings = {}, on = desk) {
  const definition = defineModule({
    ...dock,
    activate: (ctx) => dock.activate({ ...ctx, windows: { ...ctx.windows, ...calls } }),
  });
  return createDesk(on, { modules: [{ manifest: set(settings), definition }] });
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
        'Pin Blotter to the dock',
      ]);
    });
    expect(document.querySelector<HTMLElement>('.q-dock-badge')?.dataset['glyph']).toBe('2');

    (await found('[aria-label="New window of Blotter"]')).click();
    await buttonOf('blotter', 'Blotter, 3 windows open');
    expect(beside('blotter')).toEqual([]);
  });
});

describe('an app that cannot start here', () => {
  /** The test desk starts no programs, so its native app is never available. */
  const risk = {
    ...desk,
    apps: [
      ...desk.apps,
      {
        appId: 'risk',
        title: 'Risk',
        type: 'native' as const,
        details: { path: 'C:\\Tools\\risk.exe' },
      },
    ],
  };
  const named = /^Risk, unavailable: ./;

  it('says why, and again as the user opens it all the same', async () => {
    const started = await calling({}, {}, risk);
    const button = await found('[data-app="risk"] > .q-dock-tile[data-unavailable]');
    expect(button.getAttribute('aria-label')).toMatch(named);

    button.click();

    await vi.waitFor(() => {
      const [told] = started.systemNotifications;
      expect(told).toMatchObject({ title: 'Dock: Risk did not open' });
    });
  });

  it('looks like any other where the desk does not have it marked', async () => {
    await calling({}, { markUnavailable: false }, risk);
    const button = await buttonOf('risk', 'Risk');
    expect(button.hasAttribute('data-unavailable')).toBe(false);
  });
});

describe('a program on the desk', () => {
  const feed = { appId: 'feed', title: 'Feed', type: 'other' as const, details: {} };
  const withFeed = { ...desk, apps: [...desk.apps, feed] };
  const swatch = () => found('[data-app="feed"] .q-dock-swatch');

  it('has a button while it is there, beside which the user puts it on a channel', async () => {
    const started = await calling({}, { showChannels: true }, withFeed);
    await buttonOf('chart', 'Chart');
    expect(document.querySelector('[data-app="feed"]')).toBeNull();
    const { fdc3 } = await started.connect('feed');
    await buttonOf('feed', 'Feed, open');
    (await swatch()).click();
    (await found('[data-channel="fdc3.channel.3"]')).click();
    await vi.waitFor(async () => {
      expect((await fdc3.getCurrentChannel())?.id).toBe('fdc3.channel.3');
      expect((await swatch()).getAttribute('aria-label')).toContain('Channel 3');
    });
    await fdc3.leaveCurrentChannel();
    await vi.waitFor(async () => {
      expect((await swatch()).getAttribute('aria-label')).toContain('no channel');
    });
  });

  it('is told apart from others of its app, and no button opens one or brings it to the front', async () => {
    const calls = { open: vi.fn(), focus: vi.fn() };
    const started = await calling(calls, {}, withFeed);
    const { fdc3 } = await started.connect('feed');
    await fdc3.joinUserChannel('fdc3.channel.2');
    (await buttonOf('feed', 'Feed, open')).click();
    await vi.waitFor(() => {
      expect(beside('feed')).toEqual(['Feed, program 1: Channel 2']);
    });
    await started.connect('feed');
    await buttonOf('feed', 'Feed, 2 programs running');
    expect(beside('feed')).toHaveLength(2);
    expect(document.querySelector('.q-dock-windows button')).toBeNull();
    expect([calls.open, calls.focus].map((call) => call.mock.calls)).toEqual([[], []]);
  });
});

describe("an app's windows in the dock", () => {
  it('hide again at Escape, at another press and as the user goes elsewhere', async () => {
    const started = await calling();
    await started.connect('blotter');
    const button = await buttonOf('blotter', 'Blotter, open');
    const expand = () => {
      expect(rightClick(button), 'no menu of the browser').toBe(false);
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
      expand,
      () => window.dispatchEvent(new Event('blur')),
    ]) {
      expand();
      expect(beside('blotter')).toEqual([
        'Blotter, window 1',
        'New window of Blotter',
        'Pin Blotter to the dock',
      ]);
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
    rightClick(button);
    expect(beside('blotter')).toHaveLength(3);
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
    rightClick(button);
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
