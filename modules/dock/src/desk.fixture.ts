import type { ModuleInfo, ModuleManifest } from '@qordia/module';
import { createDesk } from '@qordia/testing';
import { expect, vi } from 'vitest';

import manifest from '../qordia-module.json';

const app = (appId: string, title: string) => ({
  appId,
  title,
  type: 'web' as const,
  details: { url: `${appId}/index.html` },
});
export const desk: Parameters<typeof createDesk>[0] = {
  platform: { id: 'test', name: 'Test' },
  apps: [
    app('blotter', 'Blotter'),
    { ...app('chart', 'Chart'), icons: [{ src: 'chart/icon.png' }] },
  ],
};
/** A desk that gives its apps categories, but for one, and says how two of those show. */
export const sorted: typeof desk = {
  ...desk,
  categories: [{ name: 'news' }, { name: 'Market Data', title: 'Markets' }],
  apps: [
    { ...app('blotter', 'Blotter'), categories: ['orders', 'Market data'] },
    { ...app('chart', 'Chart'), categories: ['charts', 'Charts', ' '] },
    app('notes', 'Notes'),
    { ...app('quotes', 'Quotes'), categories: ['market data'] },
  ],
};
/** The dock's manifest, with other defaults for its settings that are on or off. */
export function set(values: Partial<Record<keyof typeof manifest.contributes.settings, boolean>>) {
  const own = structuredClone(manifest) as ModuleManifest;
  for (const [name, value] of Object.entries(values)) {
    const setting = own.contributes?.settings?.[name];
    if (setting) setting.default = value;
  }
  return own;
}

/** A permission a desk may grant a module. */
type Permission = ModuleInfo['permissions'][number];

/**
 * The manifest of the dock, `own`, with the id `id` and those of what it contributes to match, asking for the
 * permissions it does but `withheld`, as a desk that does not grant those gives it.
 */
export function renamed(
  id: string,
  withheld: readonly Permission[] = [],
  own = manifest as ModuleManifest,
): ModuleManifest {
  const its = JSON.parse(JSON.stringify(own).replaceAll(own.id, id)) as ModuleManifest;
  const permissions = (own.permissions ?? []).filter((granted) => !withheld.includes(granted));
  return { ...its, permissions };
}

/** The element `selector` finds, once there is one. */
export async function found(selector: string): Promise<HTMLElement> {
  return vi.waitFor(() => {
    const element = document.querySelector<HTMLElement>(selector);
    expect(element).not.toBeNull();
    return element as HTMLElement;
  });
}

/** The button of `appId`, named `name`. */
export const buttonOf = (appId: string, name: string) =>
  found(`[data-app="${appId}"] > .q-dock-tile[aria-label="${name}"]`);

/** The button that opens the menu. */
export const opener = () => found('main [aria-label="All apps"]:not(.q-dock-group)');
/** The menu, once the dock has one. */
export const panel = () => document.querySelector<HTMLElement>('.q-dock-menu');
/** The name of what has the keyboard. */
export const focused = () => document.activeElement?.getAttribute('aria-label');

/** Right-clicks `button`, and answers whether the browser would show its own menu. */
export const rightClick = (button: HTMLElement) =>
  button.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));

/** The names of the buttons beside that of `appId`. */
export const beside = (appId: string) =>
  [...document.querySelectorAll(`[data-app="${appId}"] .q-dock-windows .q-dock-tile`)].map((tile) =>
    tile.getAttribute('aria-label'),
  );

/** The apps the dock's bar has a button for, in its order. */
export const shown = () =>
  [...document.querySelectorAll<HTMLElement>('.q-dock-app')].map((made) => made.dataset['app']);
/** Waits until the dock's bar has the buttons of `apps`. */
export const shows = (...apps: string[]) =>
  vi.waitFor(() => {
    expect(shown()).toEqual(apps);
  });

/** Has the page, which has no layout here, say that each element is `width` by `height`. */
export const lays = (width: number, height = 52) =>
  vi
    .spyOn(HTMLElement.prototype, 'getBoundingClientRect')
    .mockReturnValue(new DOMRect(0, 0, width, height));

/** Takes away what a test left on the page. */
export function cleanUp(): void {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  document.body.replaceChildren();
  document.adoptedStyleSheets = [];
  Reflect.deleteProperty(globalThis, 'fdc3');
  Reflect.deleteProperty(globalThis, '__QORDIA__');
}
