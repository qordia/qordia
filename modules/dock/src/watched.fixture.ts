import {
  type ModuleContext,
  type ModuleManifest,
  type Placement,
  type ReservedEdge,
  defineModule,
} from '@qordia/module';
import { createDesk } from '@qordia/testing';
import { expect, vi } from 'vitest';

import manifest from '../qordia-module.json';
import { desk } from './desk.fixture';
import dock from './index';

/**
 * A desk with the dock, whose window notes the strips the dock asks to keep, where it places
 * itself and each time it shows. The desk keeps strips while `keeps.now` says so, and calls
 * `onReserve` as the dock asks it to keep one or give it back. The dock's manifest is `from`.
 */
export async function watchedEdge(
  keeps: { now: boolean },
  { from = manifest, onReserve }: { from?: typeof manifest; onReserve?: () => void } = {},
) {
  const reserved: (ReservedEdge | null)[] = [];
  const placed: Placement[] = [];
  const shows: unknown[] = [];
  let context: ModuleContext | undefined;
  const watched = defineModule({
    ...dock,
    activate(ctx) {
      context = ctx;
      const window = {
        ...ctx.window,
        setBounds: (bounds: Placement) => {
          placed.push(bounds);
          return ctx.window.setBounds(bounds);
        },
        reserveEdge: async (edge: ReservedEdge | null) => {
          reserved.push(edge);
          onReserve?.();
          await ctx.window.reserveEdge(edge);
          return keeps.now;
        },
        show: (options?: { focus?: boolean }) => {
          shows.push(options);
          return ctx.window.show(options);
        },
      };
      return dock.activate({ ...ctx, window });
    },
  });
  const started = await createDesk(desk, {
    modules: [{ manifest: from as ModuleManifest, definition: watched }],
  });
  if (!context) throw new Error('the dock has not activated');
  return { reserved, placed, shows, context, desk: started };
}

/**
 * Shows the dock with its command, and waits until it has, so all it was doing before has
 * finished, as it does one thing at a time.
 */
export async function shownAgain(context: ModuleContext, shows: unknown[]): Promise<void> {
  const before = shows.length;
  await context.commands.execute('qordia.dock.show');
  await vi.waitFor(() => {
    expect(shows.length).toBeGreaterThan(before);
  });
}
