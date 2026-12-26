import type { AppMetadata, Channel } from '@finos/fdc3-standard';
import type { WindowInfo } from '@qordia/module';
import { focusKey, redraw, serially } from '@qordia/ui-kit';

import { type ChannelActions, channelPicker } from './channels';
import { type RowParts, type ShownApp, mark, windowRow } from './entry';
import type { Look } from './look';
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

/** The dock's settings of what it shows of the apps. */
type Shows = Pick<Look, 'showApps' | 'showWindows' | 'showChannels'>;

/** The dock's apps, and what to call as its settings or the open windows may have changed. */
export interface Apps {
  element: HTMLElement;
  show: (look: Shows) => void;
  refresh: () => void;
}

/** What the dock shows of the apps now. */
interface State extends Shows {
  open: readonly WindowInfo[];
  /** The app whose windows show beside its button. */
  expanded: string | undefined;
  /** The window whose channels to pick from show. */
  picking: string | undefined;
}

/** The windows of the app `appId`, or none if the dock shows none. */
function windowsOf({ open, showWindows }: State, appId: string): WindowInfo[] {
  return showWindows ? open.filter((window) => window.appId === appId) : [];
}

/** Forgets that the windows of an app, or the channels of a window, show once those are gone. */
function settle(state: State): void {
  if (state.expanded !== undefined && windowsOf(state, state.expanded).length === 0) {
    state.expanded = undefined;
  }
  if (!state.open.some(({ instanceId }) => instanceId === state.picking)) {
    state.picking = undefined;
  }
}

/** The apps the dock shows. */
function shownApps({ apps }: Desk, state: State): ShownApp[] {
  const all = [...(state.showApps ? apps : []), ...(state.showWindows ? state.open : [])];
  return [...new Set(all.map(({ appId }) => appId))].map((appId) => {
    const windows = windowsOf(state, appId);
    const title = apps.find((app) => app.appId === appId)?.title ?? windows[0]?.title ?? appId;
    return { appId, title, windows, expanded: state.expanded === appId };
  });
}

/**
 * A button for each app, open or not. It opens the app, or brings its window to the front. If the app
 * has several windows they show beside it, as they do at a right click, with a button for another.
 */
export function appButtons(ctx: Context, desk: Desk): Apps {
  const { strings, windows } = ctx;
  const element = group(strings.text('apps'));
  const state: State = {
    open: [],
    showApps: false,
    showWindows: false,
    showChannels: false,
    expanded: undefined,
    picking: undefined,
  };
  const change = (to: Partial<State>): void => {
    Object.assign(state, to);
    settle(state);
    // `entry` moves the kept buttons, and the one with the keyboard loses it then.
    const had = [...buttons.values()].find((button) => button === document.activeElement);
    redraw(element, shownApps(desk, state).map(entry));
    had?.focus();
  };
  const acts = actsOn(ctx, state, change);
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
      made.append(windowRow(strings, app, { focus: acts.focus, another, picker, badge }));
    } else if (its[0] !== undefined && its.length === 1) {
      made.append(...picker(its[0], title));
    }
    return made;
  };
  closing(element, state, change);
  return {
    element,
    show({ showApps, showWindows, showChannels }) {
      const same =
        showApps === state.showApps &&
        showWindows === state.showWindows &&
        showChannels === state.showChannels;
      if (!same) {
        change({ showApps, showWindows, showChannels });
      }
    },
    refresh: serially(async () => {
      change({ open: await windows.list() });
    }, failed('list the open windows')),
  };
}

/** What the user does with the apps' buttons. */
interface Acts {
  launch: (appId: string) => void;
  focus: (window: WindowInfo) => void;
  /** Opens the app, brings its only window to the front, or shows its windows. */
  press: (appId: string) => void;
  /** Shows the app's windows, if it has any, or hides them. */
  toggle: (appId: string) => void;
}

function actsOn({ windows }: Context, state: State, change: (to: Partial<State>) => void): Acts {
  const launch = (appId: string): void => {
    change({ expanded: undefined });
    windows.open(appId).catch(failed(`open ${appId}`));
  };
  const focus = ({ instanceId }: WindowInfo): void => {
    change({ expanded: undefined });
    windows.focus(instanceId).catch(failed('bring a window to the front'));
  };
  const toggle = (appId: string): void => {
    if (windowsOf(state, appId).length > 0) {
      const expanded = state.expanded === appId ? undefined : appId;
      change({ expanded, picking: undefined });
    }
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
  return { launch, focus, press, toggle };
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
