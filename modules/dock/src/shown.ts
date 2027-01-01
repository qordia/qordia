import type { Channel } from '@finos/fdc3-standard';
import type { CategoryInfo, DeskApp, ProgramInfo, WindowInfo } from '@qordia/module';

import type { ShownApp } from './entry';
import type { Shows } from './look';

/** An open window, or a program on the desk, whose windows the desk does not have. */
export type Running = WindowInfo | ProgramInfo;

export const isWindow = (running: Running): running is WindowInfo => 'size' in running;

/** What the desk has for the dock, as far as the desk lets it. */
export interface Desk {
  /** The desk's apps, or none if the dock may not open any. */
  apps: readonly DeskApp[];
  /** The categories of those apps, in the desk's order. */
  categories: readonly CategoryInfo[];
  /** The icon that the desk gives the menu's button, if any. */
  menuIcon: string | undefined;
  channels: readonly Channel[];
  /** Whether the dock may put windows and programs on channels. */
  picks: boolean;
}

/** What the dock shows of the apps now. */
export interface State extends Shows {
  open: readonly Running[];
  /** The desk's apps as last looked at: which can start on this computer changes. */
  apps: readonly DeskApp[];
  /** The apps the user pinned, also those the desk does not have now, once the dock has read them. */
  pins: readonly string[] | undefined;
  /** The app whose windows or programs, and the button that pins it, show beside its button. */
  expanded: string | undefined;
  /** The window or program whose channels to pick from show. */
  picking: string | undefined;
  /** Whether the menu of the desk's apps shows. */
  menu: boolean;
}

/** What closes all that opens in the dock. */
export const CLOSED = { expanded: undefined, picking: undefined, menu: false };

/** A dock that shows nothing yet, as it has not read its settings. */
export const NOTHING: State = {
  open: [],
  apps: [],
  pins: undefined,
  showMenu: false,
  showApps: false,
  pinning: false,
  markUnavailable: false,
  showWindows: false,
  showChannels: false,
  ...CLOSED,
};

/** The windows or programs of the app `appId`, or none if the dock shows none. */
function windowsOf({ open, showWindows }: State, appId: string): Running[] {
  return showWindows ? open.filter((window) => window.appId === appId) : [];
}

/** What changes as the open windows and programs are now `open`: what showed beside an app goes with its last one. */
export function opened(
  { open: before, expanded, showWindows }: State,
  open: State['open'],
): Partial<State> {
  const has = (windows: State['open']) => windows.some(({ appId }) => appId === expanded);
  return showWindows && has(before) && !has(open) ? { open, expanded: undefined } : { open };
}

/** The ids that the desk `kept` as the user's pins, whatever that is. */
export function idsIn(kept: unknown): string[] {
  const ids = Array.isArray(kept) ? (kept as unknown[]) : [];
  return ids.filter((id) => typeof id === 'string');
}

/** Forgets what showed beside an app, or the channels of a window or program, once those are gone. */
export function settle(state: State, shown: readonly ShownApp[]): void {
  if (!shown.some(({ expanded }) => expanded)) {
    state.expanded = undefined;
  }
  if (!state.open.some(({ instanceId }) => instanceId === state.picking)) {
    state.picking = undefined;
  }
}

/** The apps in none of the desk's categories, which the menu has under a heading of their own. */
export function unsorted({ apps, categories }: Desk): DeskApp[] {
  const sorted = new Set(categories.flatMap((category) => category.apps));
  return apps.filter(({ appId }) => !sorted.has(appId));
}

/** Whether the dock has a menu: on a desk that gives its apps categories, where its settings say so. */
export function hasMenu({ categories }: Desk, { showMenu }: State): boolean {
  return showMenu && categories.length > 0;
}

/** The user's pins, if they can pin apps and the dock has read them. */
function pinsOf({ pinning, pins }: State): State['pins'] {
  return pinning ? pins : undefined;
}

/** Whether the user pinned `app`. Nobody pins one that the dock cannot open, which they could only see. */
function isPinned(state: State, app: DeskApp | undefined): boolean | undefined {
  return app && pinsOf(state)?.includes(app.appId);
}

/** The app `appId` as the dock shows it now. */
export function shownApp(state: State, appId: string): ShownApp {
  const windows = windowsOf(state, appId);
  const app = state.apps.find((it) => it.appId === appId);
  const opens = app !== undefined;
  const pinned = isPinned(state, app);
  const title = app?.title ?? windows[0]?.title ?? appId;
  const more = windows.length > 0 || pinned !== undefined;
  const expanded = more && state.expanded === appId;
  const unavailable = state.markUnavailable ? app?.unavailable : undefined;
  return { appId, title, opens, windows, pinned, expanded, unavailable };
}

/** The apps the dock's bar shows, the pinned ones first, without those that only its menu has. */
export function shownApps(desk: Desk, state: State): ShownApp[] {
  const { apps } = desk;
  const pinned = pinsOf(state)?.filter((id) => apps.some(({ appId }) => appId === id)) ?? [];
  const listed = state.showMenu ? unsorted(desk) : apps;
  const others = [...(state.showApps ? listed : []), ...(state.showWindows ? state.open : [])];
  const ids = new Set([...pinned, ...others.map(({ appId }) => appId)]);
  return [...ids].map((appId) => shownApp(state, appId));
}
