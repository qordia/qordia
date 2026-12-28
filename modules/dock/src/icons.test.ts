// @vitest-environment happy-dom
import { type ModuleContext, defineModule } from '@qordia/module';
import { createDesk } from '@qordia/testing';
import { afterEach, describe, expect, it, vi } from 'vitest';

import manifest from '../qordia-module.json';
import { cleanUp, focused, found, opener, panel, set, sorted } from './desk.fixture';
import dock from './index';
import { english } from './strings';
import { watchedEdge } from './watched.fixture';

afterEach(cleanUp);

const GRID = 'data:image/svg+xml;base64,PHN2Zy8+';
const MARKETS = 'data:image/svg+xml;base64,PHN2ZyAvPg==';

/** Shows the dock on a desk that gives Markets and the button of all apps icons, which the test desk does not read. */
async function iconed(): Promise<HTMLElement> {
  const giving = (ctx: ModuleContext): ModuleContext['dock'] => ({
    categories: async () => {
      const all = await ctx.dock.categories();
      return all.map((each) => (each.title === 'Markets' ? { ...each, icon: MARKETS } : each));
    },
    items: async () => {
      const all = await ctx.dock.items();
      return all.map((item) => (item.id === 'qordia.dock.menu' ? { ...item, icon: GRID } : item));
    },
  });
  const definition = defineModule({
    ...dock,
    activate: (ctx) => dock.activate({ ...ctx, dock: giving(ctx) }),
  });
  await createDesk(sorted, { modules: [{ manifest: set({}), definition }] });
  return opener();
}

describe("the icons of the dock's menu", () => {
  it('are those the desk gives its button and its categories', async () => {
    const button = await iconed();
    expect(button.querySelector('img')?.src).toBe(GRID);
    const headings = [...document.querySelectorAll('.q-dock-section h2')];
    const each = headings.map((heading) => [
      heading.textContent,
      heading.querySelector('img')?.src,
    ]);
    expect(each).toEqual([
      ['Markets', MARKETS],
      ['Orders', undefined],
      ['Charts', undefined],
      ['Other', undefined],
    ]);
  });

  it('leave the squares and the title where one does not load', async () => {
    const button = await iconed();
    const heading = await found('.q-dock-section h2');
    for (const image of document.querySelectorAll('img[src^="data:"]')) {
      image.dispatchEvent(new Event('error'));
    }
    expect([button.querySelector('img'), heading.querySelector('img')]).toEqual([null, null]);
    expect(button.querySelector('svg')).not.toBeNull();
    expect(heading.textContent).toBe('Markets');
  });
});

describe("the command of the dock's menu", () => {
  it('shows the dock with the menu open and the keyboard on its first app', async () => {
    const { context, shows } = await watchedEdge({ now: true }, { from: manifest, on: sorted });
    await context.commands.execute('qordia.dock.open-menu');
    await vi.waitFor(() => {
      expect(focused()).toBe('Blotter');
    });
    expect(panel()?.hidden).toBe(false);
    await vi.waitFor(() => {
      expect(shows.at(-1)).toEqual({ focus: true });
    });
    // Run again, it stays open, and starts at the first app again.
    (await found('.q-dock-pin')).focus();
    await context.commands.execute('qordia.dock.open-menu');
    await vi.waitFor(() => {
      expect([panel()?.hidden, focused()]).toEqual([false, 'Blotter']);
    });
  });

  it('only shows a dock with no menu', async () => {
    const { context, shows } = await watchedEdge({ now: true }, { from: manifest });
    await context.commands.execute('qordia.dock.open-menu');
    await vi.waitFor(() => {
      expect(shows.at(-1)).toEqual({ focus: true });
    });
    expect(panel()?.hidden).toBe(true);
  });

  it("is run by a dock item that other docks show, with the button's name", () => {
    const [item] = manifest.contributes.dockItems;
    expect(item?.title).toBe(english.allApps);
    expect(manifest.contributes.commands.map(({ id }) => id)).toContain(item?.command);
  });
});
