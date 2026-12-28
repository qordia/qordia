// @vitest-environment happy-dom
import type { ModuleManifest } from '@qordia/module';
import { createDesk } from '@qordia/testing';
import { afterEach, describe, expect, it, vi } from 'vitest';

import manifest from '../qordia-module.json';
import {
  beside,
  buttonOf,
  cleanUp,
  desk,
  found,
  lays,
  set,
  shown,
  shows,
  sorted,
} from './desk.fixture';
import dock from './index';
import { watchedEdge } from './watched.fixture';

afterEach(cleanUp);

const docked = (on = sorted, settings = {}) =>
  createDesk(on, { modules: [{ manifest: set(settings), definition: dock }] });
const opener = () => found('main [aria-label="All apps"]:not(.q-dock-group)');
const panel = () => document.querySelector<HTMLElement>('.q-dock-menu');
/** Opens the menu, by mouse, or as a key does. */
async function open(detail = 1): Promise<HTMLElement> {
  const button = await opener();
  button.dispatchEvent(new MouseEvent('click', { bubbles: true, detail }));
  expect([panel()?.hidden, button.getAttribute('aria-expanded')]).toEqual([false, 'true']);
  return button;
}
/** The menu's button named `label`. */
function inMenu(label: string): HTMLElement {
  const button = panel()?.querySelector<HTMLElement>(`[aria-label="${label}"]`);
  if (!button) throw new Error(`the menu has no ${label}`);
  return button;
}
/** Shows a floating dock whose buttons need `wide` pixels. Answers where its window goes from then on. */
async function shut(wide: number) {
  lays(wide, 199);
  const { placed } = await watchedEdge({ now: true }, { from: manifest, on: sorted });
  await vi.waitFor(() => {
    expect(placed.at(-1)?.size).toEqual({ width: 300, height: 52 });
  });
  return placed;
}
const press = (key: string, more: KeyboardEventInit = {}) =>
  document.activeElement?.dispatchEvent(
    new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...more }),
  );
describe("the dock's menu", () => {
  it('has every app under its categories, and the bar those that are pinned, open or in none', async () => {
    const started = await docked();
    await shows('notes');
    await open();
    const sections = [...document.querySelectorAll('.q-dock-section')].map((section) => [
      section.querySelector('h2')?.textContent,
      ...[...section.querySelectorAll('.q-dock-name')].map((name) => name.textContent),
    ]);
    expect(sections).toEqual([
      ['Orders', 'Blotter'],
      ['Market data', 'Blotter', 'Quotes'],
      ['Charts', 'Chart'],
      ['Other', 'Notes'],
    ]);
    await started.connect('chart');
    await shows('notes', 'chart');
    await vi.waitFor(() => {
      expect(inMenu('Chart, open').dataset['open']).toBe('one');
    });
  });

  it('opens an app, or brings its window to the front, and closes', async () => {
    const started = await docked();
    await open();
    inMenu('Quotes').click();
    expect(panel()?.hidden).toBe(true);
    await buttonOf('quotes', 'Quotes, open');
    await open();
    inMenu('Quotes, open').click();
    expect(panel()?.hidden).toBe(true);
    expect(shown(), 'no other window of it').toEqual(['notes', 'quotes']);
    // The windows of an app that has several show beside its button, which gets the keyboard.
    await started.connect('quotes');
    const quotes = await buttonOf('quotes', 'Quotes, 2 windows open');
    await open();
    inMenu('Quotes, 2 windows open').click();
    expect(beside('quotes').slice(0, 2)).toEqual(['Quotes, window 1', 'Quotes, window 2']);
    expect([panel()?.hidden, document.activeElement]).toEqual([true, quotes]);
  });

  it('pins an app and takes the pin out, open and with the keyboard where it was', async () => {
    await docked();
    await open();
    const pin = inMenu('Pin Quotes to the dock');
    pin.focus();
    pin.click();
    await shows('quotes', 'notes');
    expect([panel()?.hidden, document.activeElement]).toEqual([false, pin]);
    expect(pin.getAttribute('aria-label')).toBe('Unpin Quotes from the dock');
    pin.click();
    await shows('notes');
    expect(pin.hasAttribute('data-pinned')).toBe(false);
  });
});

describe("the dock's menu, once open", () => {
  it('closes on Escape, and as the user goes elsewhere', async () => {
    await docked();
    const button = await open();
    inMenu('Chart').focus();
    press('Escape');
    expect([panel()?.hidden, document.activeElement]).toEqual([true, button]);
    const grip = await found('.q-dock-grip');
    for (const leave of [
      () => grip.dispatchEvent(new Event('pointerdown', { bubbles: true })),
      () => {
        grip.focus();
      },
      () => window.dispatchEvent(new Event('blur')),
      () => {
        button.click();
      },
    ]) {
      await open();
      leave();
      expect([panel()?.hidden, button.getAttribute('aria-expanded')]).toEqual([true, 'false']);
    }
  });
});

describe("the dock's menu, by keyboard", () => {
  it('has the keyboard on its first app, and moves it with the arrow keys', async () => {
    await docked();
    await open(0);
    const names = () => document.activeElement?.getAttribute('aria-label');
    expect(names()).toBe('Blotter');
    // The Enter that opened the menu, held, presses nothing.
    expect(press('Enter', { repeat: true })).toBe(false);
    expect(press('Enter')).toBe(true);
    const visited = ['End', 'ArrowDown', 'ArrowDown', 'ArrowDown'].map((key) => {
      press(key);
      return names();
    });
    expect(visited).toEqual(['Notes', 'Blotter', 'Blotter', 'Quotes']);
  });
});

describe('a dock with no menu', () => {
  it.each([
    ['whose apps have no categories', desk, {}, ['blotter', 'chart']],
    [
      'that its settings leave out',
      sorted,
      { showMenu: false },
      ['blotter', 'chart', 'notes', 'quotes'],
    ],
  ])('is one %s', async (_, on, settings, apps) => {
    await docked(on, settings);
    await shows(...apps);
    expect((await opener()).parentElement?.hidden).toBe(true);
  });

  it('leaves the apps only its menu has out where it shows no others', async () => {
    await docked(sorted, { showApps: false });
    await shows();
    await open();
    expect(inMenu('Notes')).not.toBeNull();
  });
});

describe("the window of a dock's menu", () => {
  it('grows under a floating dock as it opens, and shrinks as it closes', async () => {
    lays(300, 199);
    const { placed } = await watchedEdge({ now: true }, { from: manifest, on: sorted });
    const position = { x: 810, y: 12 };
    const lies = (bounds: object) =>
      vi.waitFor(() => {
        expect(placed.at(-1)).toEqual({ position, ...bounds });
      });
    const size = { width: 300, height: 52 };
    const bar = { x: 0, y: 0, ...size };
    await lies({ size });
    await open();
    // The menu is a panel of its own, and the bar stays as it is.
    const menu = { x: 0, y: 60, width: 300, height: 200 };
    await lies({ size: { width: 300, height: 260 }, parts: [bar, menu] });
    expect(document.body.dataset['menu']).toBe('below');
    press('Escape');
    (await opener()).focus();
    press('Escape');
    await lies({ size, parts: [] });
    await vi.waitFor(() => {
      expect(document.body.dataset['menu']).toBeUndefined();
    });
  });

  it('is a whole number of steps long, and its bar as long as its buttons', async () => {
    await shut(297);
    const main = document.querySelector('main');
    expect(main?.style.getPropertyValue('--dock-spare')).toBe('3px');
  });

  it('shrinks also if the menu closes as it grows', async () => {
    const placed = await shut(300);
    const heights: (number | undefined)[] = [];
    placed.push = ({ size }) => {
      window.dispatchEvent(new Event('blur'));
      return heights.push(size?.height);
    };
    await open();
    await vi.waitFor(() => {
      expect(heights).toEqual([260, 52]);
    });
    expect(panel()?.hidden).toBe(true);
  });
});

describe('the menu of a floating dock on a desk that shows all of its window', () => {
  it('touches the bar', async () => {
    lays(300, 199);
    const { placed } = await watchedEdge(
      { now: true },
      { from: manifest, on: sorted, cuts: false },
    );
    const heights = () => placed.slice(-3).map(({ size }) => size?.height);
    await open();
    await vi.waitFor(() => {
      expect(heights()).toEqual([52, 260, 252]);
    });
    expect(document.body.hasAttribute('data-apart')).toBe(false);
    window.dispatchEvent(new Event('blur'));
    await vi.waitFor(() => {
      expect(heights()).toEqual([260, 252, 52]);
    });
    await open();
    await vi.waitFor(() => {
      expect(heights(), 'it knows by now').toEqual([252, 52, 252]);
    });
  });
});

describe('the window of the menu of a dock that keeps its edge', () => {
  async function kept() {
    lays(1920, 199);
    const from = structuredClone(manifest) as ModuleManifest & typeof manifest;
    from.contributes.settings.position.default = 'bottom';
    from.contributes.settings.reserve.default = true;
    const watched = await watchedEdge({ now: true }, { from, on: sorted });
    await vi.waitFor(() => {
      expect(watched.shows).toHaveLength(1);
    });
    const grown = () =>
      vi.waitFor(() => {
        const bounds = { position: { x: 0, y: 880 }, size: { width: 1920, height: 252 } };
        expect(watched.placed.at(-1)).toEqual({ ...bounds, parts: [] });
      });
    return { ...watched, grown };
  }

  it('grows from the edge, and goes back on its strip as the menu closes', async () => {
    const { reserved, placed, grown } = await kept();
    await open();
    await grown();
    expect([document.body.dataset['menu'], reserved.length]).toEqual(['above', 1]);
    placed.length = 0;
    window.dispatchEvent(new Event('blur'));
    await vi.waitFor(() => {
      expect(document.body.dataset['menu']).toBeUndefined();
    });
    const size = { width: 1920, height: 52 };
    expect(placed).toEqual([{ position: { x: 0, y: 1080 }, size, parts: [] }]);
    expect(reserved.slice(1)).toEqual([{ edge: 'bottom', thickness: 52 }]);
  });

  it('grows again once the dock has shown, which puts it on its strip', async () => {
    const { placed, shows: showings, context, grown } = await kept();
    await open();
    await grown();
    showings.push = () => (placed.length = 0);
    await context.commands.execute('qordia.dock.show');
    await vi.waitFor(() => {
      expect(placed).toHaveLength(1);
    });
    await grown();
  });
});
