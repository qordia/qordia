import type { WindowInfo } from '@qordia/module';
import { focusKey, redraw, serially } from '@qordia/ui-kit';

import { type ChannelActions, channelPicker } from './channels';
import { type RowParts, type ShownApp, mark, markExpanded, windowRow } from './entry';
import { APPS, type Shows } from './look';
import { type Menu, appsMenu } from './menu';
import { group, tile } from './parts';
import { failed } from './placement';
import {
  CLOSED,
  type Desk,
  NOTHING,
  type State,
  hasMenu,
  idsIn,
  isWindow,
  opened,
  settle,
  shownApp,
  shownApps,
} from './shown';
import type { Context, OwnStrings } from './strings';

/** The state that keeps the ids of the apps the user pinned, in their order. */
export const PINS = 'pins';

/**
 * The dock's apps, and what to call as its settings, the open windows or what the desk keeps as the
 * user's pins may have changed.
 */
export interface Apps {
  element: HTMLElement;
  menu: Menu;
  show: (look: Shows) => void;
  refresh: () => void;
  pins: (kept: unknown) => void;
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
 * has several windows or programs they show beside it, as they do at a right click, with a button for another, and
 * one that pins the app.
 */
export function appButtons(ctx: Context, desk: Desk): Apps {
  const { strings } = ctx;
  const element = group(strings.text('apps'));
  const state: State = { ...NOTHING, apps: desk.apps };
  const change = (to: Partial<State>): void => {
    Object.assign(state, to);
    const shown = shownApps(desk, state);
    settle(state, shown);
    keepingKeyboard(element, () => {
      redraw(element, shown.map(entry));
    });
    const offered = hasMenu(desk, state);
    state.menu &&= offered;
    menu.show(offered, state.menu, ({ appId }) => shownApp(state, appId));
  };
  const { refresh, listAgain } = looking(ctx, desk, state, change);
  const acts = actsOn(ctx, state, change, opening(ctx, desk, change, listAgain));
  const menu = appsMenu(strings, desk, {
    turn(open) {
      change({ ...CLOSED, menu: open });
    },
    press(appId) {
      acts.press(appId);
      if (state.expanded === appId) {
        focusKey(element, appId);
      }
    },
    pin: acts.pin,
  });
  const entry = entries(strings, desk, acts, {
    focus: acts.focus,
    another: acts.launch,
    pin(appId, pinned) {
      change(CLOSED);
      focusKey(element, appId);
      acts.pin(appId, pinned);
    },
    picker: pickers(ctx, desk, state, change, element),
    badge: ({ channel }) =>
      state.showChannels ? undefined : desk.channels.find(({ id }) => id === channel),
  });
  closing(element, state, change);
  return {
    element,
    menu,
    show(look) {
      if (APPS.some((name) => look[name] !== state[name])) {
        change(Object.fromEntries(APPS.map((name) => [name, look[name]])));
      }
    },
    refresh,
    pins(kept) {
      change({ pins: idsIn(kept) });
    },
  };
}

/** What draws an app in the dock's bar: its button, and `parts` beside it. */
function entries(strings: OwnStrings, desk: Desk, acts: Acts, parts: RowParts) {
  // Kept, so that no icon loads again as the dock redraws.
  const buttons = new Map<string, HTMLElement>();
  return (app: ShownApp): HTMLElement => {
    const { appId, title, windows, expanded } = app;
    const button = buttons.get(appId) ?? buttonOf(app, desk, acts);
    buttons.set(appId, button);
    mark(strings, button, app);
    markExpanded(button, app);
    const made = document.createElement('div');
    made.className = 'q-dock-app';
    made.dataset['app'] = appId;
    made.append(button);
    if (expanded) {
      made.append(windowRow(strings, app, parts));
    } else if (windows[0] !== undefined && windows.length === 1) {
      made.append(...parts.picker(windows[0], title));
    }
    return made;
  };
}

/** What the user does with the apps' buttons. */
interface Acts {
  launch: (appId: string) => void;
  focus: (window: WindowInfo) => void;
  /** Opens the app, brings its only window to the front, or shows its windows or programs. */
  press: (appId: string) => void;
  /** Shows the app's windows or programs and what pins it, if it has any, or hides them. */
  toggle: (appId: string) => void;
  /** Pins the app after the others, or takes its pin out. */
  pin: (appId: string, pinned: boolean) => void;
}

/**
 * What looks again at the open windows, the programs and the native apps, and what looks only at those, as the desk
 * finds out later which of them can start here.
 */
function looking(
  { windows, channels }: Context,
  { apps, picks }: Desk,
  state: State,
  change: (to: Partial<State>) => void,
): { refresh: () => void; listAgain: () => void } {
  const look = serially(async () => {
    const listed = await Promise.all([windows.list(), picks ? channels.programs() : []]);
    change(opened(state, listed.flat()));
  }, failed('list the open windows and programs'));
  const natives = apps.some(({ native }) => native);
  const list = serially(async () => {
    change({ apps: await windows.apps() });
  }, failed('list the apps'));
  const listAgain = natives ? list : () => undefined;
  const refresh = (): void => {
    look();
    listAgain();
  };
  return { refresh, listAgain };
}

/** What opens an app, tells the user why if it does not open, and then looks at the apps with `listAgain`. */
function opening(
  { notifications, strings, windows }: Context,
  { apps }: Desk,
  change: (to: Partial<State>) => void,
  listAgain: () => void,
): Acts['launch'] {
  return (appId) => {
    change(CLOSED);
    const { title = appId } = apps.find((app) => app.appId === appId) ?? {};
    windows
      .open(appId)
      .catch(async (error: unknown) => {
        failed(`open ${appId}`)(error);
        const why = error instanceof Error ? { body: error.message } : {};
        await notifications.create({ title: strings.text('notOpened', { app: title }), ...why });
      })
      .catch(failed('say why an app did not open'))
      .finally(listAgain);
  };
}

function actsOn(
  { windows, state: kept }: Context,
  state: State,
  change: (to: Partial<State>) => void,
  launch: Acts['launch'],
): Acts {
  let pinning = Promise.resolve();
  const focus = ({ instanceId }: WindowInfo): void => {
    change(CLOSED);
    windows.focus(instanceId).catch(failed('bring a window to the front'));
  };
  const toggle = (appId: string): void => {
    change({ ...CLOSED, expanded: state.expanded === appId ? undefined : appId });
  };
  const press = (appId: string): void => {
    const { opens, windows: running } = shownApp(state, appId);
    const [first] = running;
    const beside = running.length > 1 || state.expanded === appId;
    if (first && !beside && isWindow(first)) {
      focus(first);
    } else if (!first || (opens && !beside)) {
      // The app knows its own windows: one that runs once at a time comes to the front.
      launch(appId);
    } else {
      toggle(appId);
    }
  };
  const pin = (appId: string, pinned: boolean): void => {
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

/** What makes the channel picker of a window or program, while the dock shows those. */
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
      channels.join(instanceId, channelId).catch(failed('put an app on a channel'));
    },
  };
  return (running, name) => {
    const picking = state.picking === running.instanceId;
    return state.showChannels
      ? channelPicker(strings, running, name, desk.channels, picking, actions)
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
      change(CLOSED);
    }
  });
}
