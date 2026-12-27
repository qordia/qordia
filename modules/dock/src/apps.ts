import type { AppMetadata, Channel } from '@finos/fdc3-standard';
import type { WindowInfo } from '@qordia/module';
import { focusKey, redraw, serially } from '@qordia/ui-kit';

import { type ChannelActions, channelPicker } from './channels';
import { type RowParts, type ShownApp, mark, windowRow } from './entry';
import { APPS, type Shows } from './look';
import { group, tile } from './parts';
import { failed } from './placement';
import type { Context } from './strings';

/** What the desk has for the dock, as far as the desk lets it. */
export interface Desk {
  /** The desk's apps, or none if the dock may not open any. */
  apps: readonly AppMetadata[];
  channels: readonly Channel[];
  /** Whether the dock may open apps, and put their windows on channels. */
  launches: boolean;
  picks: boolean;
}

/** The state that keeps the ids of the apps the user pinned, in their order. */
export const PINS = 'pins';

/**
 * The dock's apps, and what to call as its settings, the open windows or what the desk keeps as the
 * user's pins may have changed.
 */
export interface Apps {
  element: HTMLElement;
  show: (look: Shows) => void;
  refresh: () => void;
  pins: (kept: unknown) => void;
}

/** What the dock shows of the apps now. */
interface State extends Shows {
  open: readonly WindowInfo[];
  /** The apps the user pinned, also those the desk does not have now, once the dock has read them. */
  pins: readonly string[] | undefined;
  /** The app whose windows, and the button that pins it, show beside its button. */
  expanded: string | undefined;
  /** The window whose channels to pick from show. */
  picking: string | undefined;
}

/** The windows of the app `appId`, or none if the dock shows none. */
function windowsOf({ open, showWindows }: State, appId: string): WindowInfo[] {
  return showWindows ? open.filter((window) => window.appId === appId) : [];
}

/** What changes as the open windows are now `open`: what showed beside an app goes with its last one. */
function opened(
  { open: before, expanded, showWindows }: State,
  open: State['open'],
): Partial<State> {
  const has = (windows: State['open']) => windows.some(({ appId }) => appId === expanded);
  return showWindows && has(before) && !has(open) ? { open, expanded: undefined } : { open };
}

/** The ids that the desk `kept` as the user's pins, whatever that is. */
function idsIn(kept: unknown): string[] {
  const ids = Array.isArray(kept) ? (kept as unknown[]) : [];
  return ids.filter((id) => typeof id === 'string');
}

/** Forgets what showed beside an app, or the channels of a window, once those are gone. */
function settle(state: State, shown: readonly ShownApp[]): void {
  if (!shown.some(({ expanded }) => expanded)) {
    state.expanded = undefined;
  }
  if (!state.open.some(({ instanceId }) => instanceId === state.picking)) {
    state.picking = undefined;
  }
}

/** The apps the dock shows, the pinned ones first. */
function shownApps({ apps }: Desk, state: State): ShownApp[] {
  const pins = state.pinning ? state.pins : undefined;
  const pinned = pins?.filter((id) => apps.some(({ appId }) => appId === id)) ?? [];
  const others = [...(state.showApps ? apps : []), ...(state.showWindows ? state.open : [])];
  return [...new Set([...pinned, ...others.map(({ appId }) => appId)])].map((appId) => {
    const windows = windowsOf(state, appId);
    const title = apps.find((app) => app.appId === appId)?.title ?? windows[0]?.title ?? appId;
    const more = windows.length > 0 || pins !== undefined;
    const expanded = more && state.expanded === appId;
    return { appId, title, windows, pinned: pins?.includes(appId), expanded };
  });
}

/**
 * Has `draw` draw the apps in `element` again. A kept button that it moves loses the keyboard, and gets
 * it back, or if its app is gone, the next one does.
 */
function keepingKeyboard(element: HTMLElement, draw: () => void): void {
  const active = document.activeElement;
  const at = [...element.children].findIndex((app) => app.contains(active));
  draw();
  if (at < 0 || element.contains(document.activeElement)) {
    return;
  }
  const next = element.children[at] ?? element.lastElementChild;
  const button = element.contains(active) ? active : next?.querySelector('.q-dock-tile');
  if (button instanceof HTMLElement) {
    button.focus();
  }
}

/**
 * A button for each app, open or not. It opens the app, or brings its window to the front. If the app
 * has several windows they show beside it, as they do at a right click, with a button for another, and
 * one that pins the app.
 */
export function appButtons(ctx: Context, desk: Desk): Apps {
  const { strings, windows } = ctx;
  const element = group(strings.text('apps'));
  const state: State = {
    open: [],
    pins: undefined,
    showApps: false,
    pinning: false,
    showWindows: false,
    showChannels: false,
    expanded: undefined,
    picking: undefined,
  };
  const change = (to: Partial<State>): void => {
    Object.assign(state, to);
    const shown = shownApps(desk, state);
    settle(state, shown);
    keepingKeyboard(element, () => {
      redraw(element, shown.map(entry));
    });
  };
  const acts = actsOn(ctx, state, change, element);
  const picker = pickers(ctx, desk, state, change, element);
  const badge: RowParts['badge'] = ({ channel }) =>
    state.showChannels ? undefined : desk.channels.find(({ id }) => id === channel);
  // Kept, so that no icon loads again as the dock redraws.
  const buttons = new Map<string, HTMLElement>();
  const entry = (app: ShownApp): HTMLElement => {
    const { appId, title, windows: its, expanded } = app;
    const button = buttons.get(appId) ?? buttonOf(app, desk, acts);
    buttons.set(appId, button);
    mark(strings, button, app);
    const made = document.createElement('div');
    made.className = 'q-dock-app';
    made.dataset['app'] = appId;
    made.append(button);
    if (expanded) {
      const another = desk.launches ? acts.launch : undefined;
      made.append(windowRow(strings, app, { ...acts, another, picker, badge }));
    } else if (its[0] !== undefined && its.length === 1) {
      made.append(...picker(its[0], title));
    }
    return made;
  };
  closing(element, state, change);
  return {
    element,
    show({ showApps, pinning, showWindows, showChannels }) {
      const shows: Shows = { showApps, pinning, showWindows, showChannels };
      if (APPS.some((name) => shows[name] !== state[name])) {
        change(shows);
      }
    },
    refresh: serially(async () => {
      change(opened(state, await windows.list()));
    }, failed('list the open windows')),
    pins(kept) {
      change({ pins: idsIn(kept) });
    },
  };
}

/** What the user does with the apps' buttons. */
interface Acts {
  launch: (appId: string) => void;
  focus: (window: WindowInfo) => void;
  /** Opens the app, brings its only window to the front, or shows its windows. */
  press: (appId: string) => void;
  /** Shows the app's windows and what pins it, if it has either, or hides them. */
  toggle: (appId: string) => void;
  /** Pins the app after the others, or takes its pin out. */
  pin: (appId: string, pinned: boolean) => void;
}

function actsOn(
  { windows, state: kept }: Context,
  state: State,
  change: (to: Partial<State>) => void,
  element: HTMLElement,
): Acts {
  let pinning = Promise.resolve();
  const launch = (appId: string): void => {
    change({ expanded: undefined });
    windows.open(appId).catch(failed(`open ${appId}`));
  };
  const focus = ({ instanceId }: WindowInfo): void => {
    change({ expanded: undefined });
    windows.focus(instanceId).catch(failed('bring a window to the front'));
  };
  const toggle = (appId: string): void => {
    const expanded = state.expanded === appId ? undefined : appId;
    change({ expanded, picking: undefined });
  };
  const press = (appId: string): void => {
    const [first, ...more] = windowsOf(state, appId);
    if (first === undefined) {
      launch(appId);
    } else if (more.length > 0 || state.expanded === appId) {
      toggle(appId);
    } else {
      focus(first);
    }
  };
  const pin = (appId: string, pinned: boolean): void => {
    change({ expanded: undefined });
    focusKey(element, appId);
    const keep = async (): Promise<void> => {
      const others = idsIn(await kept.get(PINS)).filter((id) => id !== appId);
      // The desk then says what it keeps, here and on the user's other computers.
      await kept.set(PINS, pinned ? [...others, appId] : others);
    };
    // One at a time, each from what the one before it left.
    pinning = pinning.then(keep).catch(failed('keep the pinned apps'));
  };
  return { launch, focus, press, toggle, pin };
}

/** The button of an app, with its icon. */
function buttonOf({ appId, title }: ShownApp, { apps }: Desk, { press, toggle }: Acts) {
  const icons = apps.find((app) => app.appId === appId)?.icons;
  const made = tile(title, icons, () => {
    press(appId);
  });
  made.dataset['key'] = appId;
  made.addEventListener('contextmenu', (event) => {
    event.preventDefault();
    toggle(appId);
  });
  return made;
}

/** What makes the channel picker of a window, while the dock shows those. */
function pickers(
  { strings, channels }: Context,
  desk: Desk,
  state: State,
  change: (to: Partial<State>) => void,
  element: HTMLElement,
): RowParts['picker'] {
  const actions: ChannelActions = {
    toggle: desk.picks
      ? (instanceId) => {
          change({ picking: state.picking === instanceId ? undefined : instanceId });
        }
      : undefined,
    join: (instanceId, channelId) => {
      change({ picking: undefined });
      focusKey(element, `${instanceId} channel`);
      channels.join(instanceId, channelId).catch(failed('put a window on a channel'));
    },
  };
  return (window, name) => {
    const picking = state.picking === window.instanceId;
    return state.showChannels
      ? channelPicker(strings, window, name, desk.channels, picking, actions)
      : [];
  };
}

/** Has what opened beside a button close at Escape, or as the user goes elsewhere. */
function closing(element: HTMLElement, state: State, change: (to: Partial<State>) => void): void {
  element.addEventListener('keydown', ({ key }) => {
    const { picking, expanded } = state;
    if (key !== 'Escape') {
      return;
    }
    if (picking !== undefined) {
      change({ picking: undefined });
      focusKey(element, `${picking} channel`);
    } else if (expanded !== undefined) {
      change({ expanded: undefined });
      focusKey(element, expanded);
    }
  });
  globalThis.addEventListener('blur', () => {
    if ((state.picking ?? state.expanded) !== undefined) {
      change({ expanded: undefined, picking: undefined });
    }
  });
}
