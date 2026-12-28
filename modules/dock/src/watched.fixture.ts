import {
  type ModuleContext,
  type ModuleManifest,
  type PartedPlacement,
  type Placement,
  type ReservedEdge,
  defineModule,
} from '@qordia/module';
import { createDesk } from '@qordia/testing';
import { expect, vi } from 'vitest';

import manifest from '../qordia-module.json';
import { desk } from './desk.fixture';
import dock from './index';

/** The dock's manifest, with the dock along the left unless a setting says otherwise. */
export const onTheLeft = structuredClone(manifest);
onTheLeft.contributes.settings.position.default = 'left';

/**
 * The dock's manifest, the settings machine policy locks, and what to call as the dock asks for a
 * strip, before it sets a setting, and as it asks for the monitors.
 */
interface Watched {
  from?: typeof manifest;
  on?: typeof desk;
  locked?: string[];
  onReserve?: () => void;
  onSet?: () => Promise<void>;
  onMonitors?: () => void;
  /** What the desk keeps of where the dock was. */
  left?: unknown;
  /** Whether the desk has only the parts of a window show that it is given, as on Windows. It does. */
  cuts?: boolean;
}

/**
 * A desk with the dock, whose window notes the strips the dock asks to keep, where it places
 * itself and each time it shows. The desk keeps strips while `keeps.now` says so, and calls
 * `onReserve` as the dock asks it to keep one or give it back.
 */
export async function watchedEdge(
  keeps: { now: boolean },
  { from = onTheLeft, on = desk, locked = [], left, cuts = true, ...hears }: Watched = {},
) {
  const reserved: (ReservedEdge | null)[] = [];
  const placed: Placement[] = [];
  const shows: unknown[] = [];
  let context: ModuleContext | undefined;
  const watched = defineModule({
    ...dock,
    async activate(ctx) {
      context = ctx;
      if (left !== undefined) {
        await ctx.state.set('place', left, { sensitive: true });
      }
      const window = {
        ...ctx.window,
        monitors: () => {
          hears.onMonitors?.();
          return ctx.window.monitors();
        },
        setBounds: async (bounds: Placement | PartedPlacement) => {
          placed.push(bounds);
          await ctx.window.setBounds(bounds);
          return cuts && 'parts' in bounds && bounds.parts.length > 0;
        },
        reserveEdge: async (edge: ReservedEdge | null) => {
          reserved.push(edge);
          hears.onReserve?.();
          await ctx.window.reserveEdge(edge);
          return keeps.now;
        },
        show: (options?: { focus?: boolean }) => {
          shows.push(options);
          return ctx.window.show(options);
        },
      };
      const settings: ModuleContext['settings'] = {
        ...ctx.settings,
        set: async (name, value) => {
          await hears.onSet?.();
          await ctx.settings.set(name, value);
        },
      };
      await dock.activate({ ...ctx, window, settings });
    },
  });
  const started = await createDesk(on, {
    modules: [{ manifest: from as ModuleManifest, definition: watched }],
    locked,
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
