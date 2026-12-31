import type { ModuleContext } from '@qordia/module';

import type { Apps } from './apps';
import { px } from './parts';
import { type DockSize, THICKNESS, type Where, isSide } from './place';
import { STEP } from './unfold';

/** The settings that place the dock. */
export const PLACING = ['position', 'size', 'reserve', 'autoHide'] as const;
/** The settings of what the dock shows of the apps. */
export const APPS = [
  'showMenu',
  'showApps',
  'pinning',
  'markUnavailable',
  'showWindows',
  'showChannels',
] as const;
/** Every setting the dock reads. */
export const SETTINGS = [...PLACING, ...APPS, 'showTools'] as const;

/** The dock's settings, by name. */
export interface Look extends Shows, Record<'reserve' | 'autoHide' | 'showTools', boolean> {
  position: Where;
  size: DockSize;
}

/** The dock's settings of what it shows of the apps, by name. */
export type Shows = Record<(typeof APPS)[number], boolean>;

/** The dock's bar, and the groups of it its settings may leave out. */
export interface Bar {
  main: HTMLElement;
  apps: Apps;
  tools: HTMLElement;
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
export function layOut({ main, apps, tools }: Bar, look: Look, locked: boolean): void {
  main.classList.toggle('q-dock-side', isSide(look.position));
  main.classList.toggle('q-dock-floating', look.position === 'floating');
  main.classList.toggle('q-dock-fixed', locked && look.position !== 'floating');
  document.body.style.setProperty('--dock-thick', px(THICKNESS[look.size]));
  apps.show(look);
  tools.hidden = !look.showTools;
}

/** How long `bar` is as it floats, with all its buttons in sight, in at most `room` pixels. */
export function lengthOf({ main }: Bar, room: number): number {
  main.style.setProperty('--dock-room', px(room));
  const { width } = main.getBoundingClientRect();
  const long = Math.min(Math.ceil(width / STEP) * STEP, room);
  // What its window has after it, there too where the window ends with it, so that it stays in place.
  main.style.setProperty('--dock-spare', px(Math.max(0, long - width)));
  return long;
}
