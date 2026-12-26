import type { ModuleContext } from '@qordia/module';

import { type DockSize, THICKNESS, type Where, isSide } from './place';

/** The settings that place the dock. */
export const PLACING = ['position', 'size', 'reserve', 'autoHide'] as const;
/** The settings of the groups of buttons the dock may leave out. */
const GROUPS = ['showApps', 'showWindows', 'showTools'] as const;
/** Every setting the dock reads. */
export const SETTINGS = [...PLACING, ...GROUPS, 'showChannels'] as const;

/** The dock's settings, by name. */
export interface Look extends Record<
  (typeof GROUPS)[number] | 'reserve' | 'autoHide' | 'showChannels',
  boolean
> {
  position: Where;
  size: DockSize;
}

/** The dock's bar, and the groups of it its settings may leave out. */
export interface Bar {
  main: HTMLElement;
  groups: Partial<Record<(typeof GROUPS)[number], HTMLElement>>;
}

/** The dock's settings now. */
export async function lookOf({ settings }: ModuleContext): Promise<Look> {
  const values = await Promise.all(SETTINGS.map((name) => settings.get(name)));
  return Object.fromEntries(SETTINGS.map((name, at) => [name, values[at]])) as unknown as Look;
}

/**
 * Lays `bar` out as `look` says: which way its buttons run, how big they are and what shows. A dock
 * `locked` to its edge has no grip.
 */
export function layOut({ main, groups }: Bar, look: Look, locked: boolean): void {
  main.classList.toggle('q-dock-side', isSide(look.position));
  main.classList.toggle('q-dock-floating', look.position === 'floating');
  main.classList.toggle('q-dock-fixed', locked && look.position !== 'floating');
  main.classList.toggle('q-dock-no-channels', !look.showChannels);
  main.style.setProperty('--dock-thick', `${String(THICKNESS[look.size])}px`);
  for (const name of GROUPS) {
    const part = groups[name];
    if (part !== undefined) {
      part.hidden = !look[name];
    }
  }
}

/** How long `bar` is as it floats, with all its buttons in sight, in at most `room` pixels. */
export function lengthOf({ main }: Bar, room: number): number {
  main.style.setProperty('--dock-room', `${String(room)}px`);
  return Math.ceil(main.getBoundingClientRect().width);
}
