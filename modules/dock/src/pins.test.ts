// @vitest-environment happy-dom
import { type ModuleContext, defineModule } from '@qordia/module';
import { createDesk } from '@qordia/testing';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { beside, buttonOf, cleanUp, desk, found, rightClick, set } from './desk.fixture';
import dock from './index';

afterEach(cleanUp);

/** A desk with a dock with `settings`, whose user pinned `pins` before, and whose `calls` stand in. */
async function pinned(pins: unknown, settings = {}, calls: Partial<ModuleContext['state']> = {}) {
  let context: ModuleContext | undefined;
  const definition = defineModule({
    ...dock,
    async activate(ctx) {
      context = ctx;
      await ctx.state.set('pins', pins);
      await dock.activate({ ...ctx, state: { ...ctx.state, ...calls } });
    },
  });
  const started = await createDesk(desk, { modules: [{ manifest: set(settings), definition }] });
  if (!context) throw new Error('the dock has not activated');
  return { started, state: context.state };
}

const shown = () =>
  [...document.querySelectorAll<HTMLElement>('.q-dock-app')].map((app) => app.dataset['app']);
const shows = (...apps: string[]) =>
  vi.waitFor(() => {
    expect(shown()).toEqual(apps);
  });
/** Presses what pins or unpins the app `name`, whose button is `button`. */
async function turn(button: HTMLElement, does: string) {
  rightClick(button);
  (await found(`[aria-label="${does}"]`)).click();
}

describe('the apps the user pins', () => {
  it('come first, in the order they pinned them, and go back as they take the pin out', async () => {
    const { state } = await pinned([]);
    await shows('blotter', 'chart');
    const chart = await buttonOf('chart', 'Chart');
    rightClick(chart);
    expect(beside('chart'), 'no window to list').toEqual(['Pin Chart to the dock']);
    await turn(await buttonOf('blotter', 'Blotter'), 'Pin Blotter to the dock');
    expect(beside('blotter')).toEqual([]);
    await vi.waitFor(async () => {
      expect(await state.get('pins')).toEqual(['blotter']);
    });
    await turn(chart, 'Pin Chart to the dock');
    expect(document.activeElement, 'the keyboard is on its button').toBe(chart);
    await vi.waitFor(async () => {
      expect(await state.get('pins')).toEqual(['blotter', 'chart']);
    });
    await turn(await buttonOf('blotter', 'Blotter'), 'Unpin Blotter from the dock');
    await shows('chart', 'blotter');
    await turn(chart, 'Unpin Chart from the dock');
    await shows('blotter', 'chart');
    expect(await state.get('pins')).toEqual([]);
  });

  it('are there from the start, and change as they do on another computer', async () => {
    const { state } = await pinned(['gone', 'chart']);
    await shows('chart', 'blotter');
    await state.set('pins', ['blotter']);
    await shows('blotter', 'chart');
    // What no dock keeps pins nothing.
    await state.set('pins', { chart: true });
    await shows('blotter', 'chart');
    await state.set('pins', [7, 'chart']);
    await shows('chart', 'blotter');
  });

  it('stay in the dock where it shows no others, and the next takes the keyboard', async () => {
    const { started, state } = await pinned(['gone', 'chart', 'blotter'], { showApps: false });
    await shows('chart', 'blotter');
    await turn(await buttonOf('chart', 'Chart'), 'Unpin Chart from the dock');
    await shows('blotter');
    expect(document.activeElement).toBe(await buttonOf('blotter', 'Blotter'));
    expect(await state.get('pins'), 'an app the desk may have again').toEqual(['gone', 'blotter']);
    await started.connect('chart');
    await buttonOf('chart', 'Chart, open');
    await shows('blotter', 'chart');
  });
});

describe("the user's pins", () => {
  it('are all kept when they pin two at once', async () => {
    const { state } = await pinned([]);
    for (const [appId, name] of [
      ['chart', 'Chart'],
      ['blotter', 'Blotter'],
    ] as const) {
      rightClick(await buttonOf(appId, name));
      document.querySelector<HTMLElement>(`[aria-label="Pin ${name} to the dock"]`)?.click();
    }
    await vi.waitFor(async () => {
      expect(await state.get('pins')).toEqual(['chart', 'blotter']);
    });
  });

  it('stay as they are while the dock cannot read them', async () => {
    const logged = vi.spyOn(console, 'error').mockImplementation(() => undefined);
    const error = new Error('the store is busy');
    const { state } = await pinned(['chart'], {}, { subscribe: () => Promise.reject(error) });
    await shows('blotter', 'chart');
    expect(logged).toHaveBeenCalledWith('Qordia: the dock could not read the pinned apps', error);
    rightClick(await buttonOf('blotter', 'Blotter'));
    expect(beside('blotter'), 'nothing to pin it with').toEqual([]);
    expect(await state.get('pins')).toEqual(['chart']);
  });

  it('are not first where the desk turned pinning off, and nothing pins one', async () => {
    const { started } = await pinned(['chart'], { pinning: false });
    await shows('blotter', 'chart');
    rightClick(await buttonOf('chart', 'Chart'));
    expect(beside('chart')).toEqual([]);
    await started.connect('chart');
    rightClick(await buttonOf('chart', 'Chart, open'));
    expect(beside('chart')).toEqual(['Chart, window 1', 'New window of Chart']);
  });
});
