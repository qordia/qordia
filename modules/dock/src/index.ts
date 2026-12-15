/**
 * Qordia's dock: a bar along an edge of the primary monitor, or floating. It opens the desk's apps,
 * shows each open app window and the user channel it is on, puts windows on other channels, runs
 * the buttons the desk's modules contribute, signs the user out on a desk they sign in to, and can
 * keep its edge of the screen, so windows maximise beside it, or hide beyond it.
 *
 * @packageDocumentation
 */
import type { AppMetadata, Channel } from '@finos/fdc3-standard';
import {
  type DockItemInfo,
  type ModuleContext,
  type Monitor,
  type Position,
  type ReservedEdge,
  type WindowInfo,
  defineModule,
} from '@qordia/module';
import { adoptKit, failures, focusKey, onScaleChange, redraw, serially } from '@qordia/ui-kit';

import { type Hider, hider } from './hide';
import { CSS, type WindowActions, grip, group, signOutTile, tile, windowEntry } from './parts';
import { type DockSize, THICKNESS, type Where, along, floating, isSide, parked } from './place';
import { type OwnStrings, english } from './strings';

/** The events after which the dock lists the open windows again. */
const CHANGES = ['app.launched', 'app.closed', 'window.channelChanged'] as const;
/** The settings that place the dock. */
const PLACING = ['position', 'size', 'reserve', 'autoHide'] as const;
/** The settings of the groups of buttons the dock may leave out. */
const GROUPS = ['showApps', 'showWindows', 'showTools'] as const;
/** Every setting the dock reads. */
const SETTINGS = [...PLACING, ...GROUPS, 'showChannels'] as const;

const failed = failures('the dock');

/** What the dock's code gets, its own strings named. */
type Context = ModuleContext<keyof typeof english>;

/** The dock's settings, by name. */
interface Look extends Record<
  (typeof GROUPS)[number] | 'reserve' | 'autoHide' | 'showChannels',
  boolean
> {
  position: Where;
  size: DockSize;
}

/** The dock's bar, and the groups of it its settings may leave out. */
interface Bar {
  main: HTMLElement;
  groups: Partial<Record<(typeof GROUPS)[number], HTMLElement>>;
}

/** The dock's settings now. */
async function lookOf({ settings }: ModuleContext): Promise<Look> {
  const values = await Promise.all(SETTINGS.map((name) => settings.get(name)));
  return Object.fromEntries(SETTINGS.map((name, at) => [name, values[at]])) as unknown as Look;
}

/**
 * Lays `bar` out as `look` says: which way its buttons run, how big they are, what shows, and
 * whether it has the grip a floating dock moves by.
 */
function layOut({ main, groups }: Bar, look: Look): void {
  main.classList.toggle('q-dock-side', isSide(look.position));
  main.classList.toggle('q-dock-floating', look.position === 'floating');
  main.classList.toggle('q-dock-no-channels', !look.showChannels);
  main.style.setProperty('--dock-thick', `${String(THICKNESS[look.size])}px`);
  for (const name of GROUPS) {
    const part = groups[name];
    if (part !== undefined) {
      part.hidden = !look[name];
    }
  }
}

/**
 * Calls `changed` as the screen or its work area changes, where the page hears it: WebView2 does,
 * as the Window Management API has it, and WebKit does not.
 */
function onScreenChange(changed: () => void): void {
  if ('onchange' in screen) {
    (screen as unknown as EventTarget).addEventListener('change', changed);
  }
}

/**
 * The name of `window` for people: its app's title, and when `all` has more windows of the app,
 * its place among them, counting those up to it in `before`.
 */
function nameOf(
  strings: OwnStrings,
  window: WindowInfo,
  before: readonly WindowInfo[],
  all: readonly WindowInfo[],
) {
  const ofApp = (w: WindowInfo) => w.appId === window.appId;
  if (all.filter(ofApp).length < 2) {
    return window.title;
  }
  return strings.text('windowOfApp', { app: window.title, number: before.filter(ofApp).length });
}

/** A tile for each of the desk's apps, which opens a window of it. */
function appTiles({ windows, strings }: Context, apps: readonly AppMetadata[]): HTMLElement {
  const tiles = group(strings.text('apps'));
  for (const { appId, title, icons } of apps) {
    const open = (): void => {
      windows.open(appId).catch(failed(`open ${appId}`));
    };
    tiles.append(tile(title ?? appId, icons, open));
  }
  return tiles;
}

/** A tile for each dock item of the desk's modules, which runs its command. */
function itemTiles({ commands, strings }: Context, items: readonly DockItemInfo[]): HTMLElement {
  const tiles = group(strings.text('tools'));
  for (const { title, icon, command } of items) {
    const run = (): void => {
      commands.execute(command).catch(failed(`run ${command}`));
    };
    tiles.append(tile(title, icon === undefined ? undefined : [{ src: icon }], run));
  }
  return tiles;
}

/**
 * The open app windows, each with its user channel, which the user changes if the dock `picks`.
 * Answers its element, and what to call when the windows may have changed.
 */
function openWindows(
  { windows, channels: picker, strings }: Context,
  apps: readonly AppMetadata[],
  channels: readonly Channel[],
  picks: boolean,
): { element: HTMLElement; refresh: () => void } {
  const element = group(strings.text('openWindows'), 'q-dock-windows');
  let shown: WindowInfo[] = [];
  let expanded: string | null = null;
  const draw = (): void => {
    const icons = (appId: string) => apps.find((app) => app.appId === appId)?.icons;
    const entry = (w: WindowInfo, at: number) => {
      const name = nameOf(strings, w, shown.slice(0, at + 1), shown);
      const open = w.instanceId === expanded;
      return windowEntry(strings, w, name, icons(w.appId), channels, open, actions);
    };
    redraw(element, shown.map(entry));
  };
  const close = (instanceId: string): void => {
    expanded = null;
    draw();
    focusKey(element, `${instanceId} channel`);
  };
  const toggle = (instanceId: string): void => {
    if (expanded === instanceId) {
      close(instanceId);
    } else {
      expanded = instanceId;
      draw();
    }
  };
  const actions: WindowActions = {
    focus: (instanceId) => {
      windows.focus(instanceId).catch(failed('bring a window to the front'));
    },
    toggle: picks ? toggle : undefined,
    join: (instanceId, channelId) => {
      close(instanceId);
      picker.join(instanceId, channelId).catch(failed('put a window on a channel'));
    },
  };
  element.addEventListener('keydown', (event) => {
    if (event.key === 'Escape' && expanded !== null) {
      close(expanded);
    }
  });
  const refresh = serially(async () => {
    shown = await windows.list();
    expanded = shown.some((w) => w.instanceId === expanded) ? expanded : null;
    draw();
  }, failed('list the open windows'));
  return { element, refresh };
}

/**
 * The dock's bar, with only the parts the desk granted it the permissions for. Its open windows,
 * if it shows them, are listed again as they change.
 */
async function barOf(ctx: Context): Promise<Bar> {
  const { module, fdc3, windows, dock, auth, events, strings } = ctx;
  const launches = module.permissions.includes('apps.launch');
  const manages = module.permissions.includes('windows.manage');
  const signsOut = module.permissions.includes('auth.signOut');
  const [apps, channels, items, session] = await Promise.all([
    launches ? windows.apps() : [],
    manages ? fdc3.getUserChannels() : [],
    dock.items(),
    signsOut ? auth.getSession() : null,
  ]);
  const main = document.createElement('main');
  const groups: Bar['groups'] = {};
  if (launches) {
    groups.showApps = main.appendChild(appTiles(ctx, apps));
  }
  if (manages) {
    const picks = module.permissions.includes('channels.manage');
    const shown = openWindows(ctx, apps, channels, picks);
    groups.showWindows = main.appendChild(shown.element);
    await Promise.all(CHANGES.map((type) => events.on(type, shown.refresh)));
    shown.refresh();
  }
  groups.showTools = main.appendChild(itemTiles(ctx, items));
  if (session !== null) {
    main.append(
      signOutTile(strings, () => {
        auth.signOut().catch(failed('sign out'));
      }),
    );
  }
  return { main, groups };
}

/** The strip a dock that keeps its edge asks for, if it does. */
function stripOf({ position, reserve, autoHide, size }: Look): ReservedEdge | null {
  if (!reserve || autoHide || position === 'floating') {
    return null;
  }
  return { edge: position, thickness: THICKNESS[size] };
}

/**
 * Where the dock goes on `monitors` as `look` says: floating, near `at`, or along its edge, and
 * beyond it if `hidden`. Says too whether it can hide there.
 */
function spot(monitors: Monitor[], look: Look, at: Position | undefined, hidden: boolean) {
  const [primary, ...others] = monitors;
  if (primary === undefined) {
    return undefined;
  }
  const thick = THICKNESS[look.size];
  if (look.position === 'floating') {
    return { placed: floating(primary, at, thick), canHide: false };
  }
  const away = parked(primary, others, look.position, thick);
  const placed = hidden && away ? away : along(primary, look.position, thick);
  return { placed, canHide: away !== undefined };
}

/** What placing the dock keeps from one turn to the next. */
interface Placing {
  look: Look | undefined;
  /** Whether a setting changed since the dock read them. */
  stale: boolean;
  /** Whether the next turn shows the dock and asks for its strip again, and gives it the keyboard. */
  due: 'show' | 'focus' | undefined;
  /** Whether the desk keeps strips at all, which only Windows does. */
  keepsStrips: boolean;
  /** Where the floating dock is. */
  at: Position | undefined;
  /** Whether the dock can hide beyond its edge. */
  canHide: boolean;
}

/** One turn of placing the dock: see `placement`. */
async function turn(ctx: ModuleContext, bar: Bar, state: Placing, hiding: Hider): Promise<void> {
  const { module, window } = ctx;
  const { due } = state;
  state.due = undefined;
  if (state.stale || state.look === undefined) {
    state.stale = false;
    // A setting that cannot be read is read again next turn.
    state.look = await lookOf(ctx).catch((error: unknown) => {
      state.stale = true;
      throw error;
    });
    layOut(bar, state.look);
  }
  const now = state.look;
  const strip = stripOf(now);
  if (due !== undefined) {
    // A dock that shows comes out, and hides again once the pointer is away.
    hiding.reveal();
  }
  if (due !== undefined && module.permissions.includes('screen.reserve')) {
    // The desk puts a dock that keeps its edge there, and keeps it again as the dock shows.
    state.keepsStrips = await window.reserveEdge(strip);
  }
  if (!(strip && state.keepsStrips)) {
    await window.place((monitors) => {
      const found = spot(monitors, now, state.at, hiding.hidden);
      state.canHide = found?.canHide ?? state.canHide;
      state.at = now.position === 'floating' ? (found?.placed.position ?? state.at) : state.at;
      return found?.placed;
    });
  }
  if (due !== undefined) {
    await window.show({ focus: due === 'focus' });
  }
}

/**
 * Places the dock as its settings say, one turn at a time, so a change of screen cannot place it
 * as it takes its place. It reads the settings at its first turn and at the first after `relook`
 * or `relayOut`. Answers what to call to place it again: `settle` where it is; `arrange`, and
 * `relook` once a setting that places it changed, to show it too and ask for its strip again;
 * `enter` to give it the keyboard as well; and `moveTo` to move a floating dock, which is at
 * `floatingAt()`.
 */
function placement(ctx: ModuleContext, bar: Bar) {
  const state: Placing = {
    look: undefined,
    stale: true,
    due: undefined,
    keepsStrips: false,
    at: undefined,
    canHide: false,
  };
  const hiding = hider(
    () => state.canHide && state.look?.autoHide === true,
    () => {
      settle();
    },
  );
  const settle = serially(() => turn(ctx, bar, state, hiding), failed('take its place'));
  const arrange = (): void => {
    state.due ??= 'show';
    settle();
  };
  const enter = (): void => {
    state.due = 'focus';
    settle();
  };
  const relayOut = (): void => {
    state.stale = true;
    settle();
  };
  const relook = (): void => {
    state.stale = true;
    arrange();
  };
  const moveTo = (to: Position): void => {
    state.at = to;
    settle();
  };
  const floatingAt = () => (state.look?.position === 'floating' ? state.at : undefined);
  return { settle, arrange, enter, relook, relayOut, moveTo, floatingAt };
}

export default defineModule({
  strings: { en: english },
  async activate(ctx) {
    adoptKit(CSS);
    const { module, settings, window, commands, strings } = ctx;
    const bar = await barOf(ctx);
    document.body.replaceChildren(bar.main);
    const { settle, arrange, enter, relook, relayOut, moveTo, floatingAt } = placement(ctx, bar);
    bar.main.prepend(grip(strings, floatingAt, moveTo));
    // Listening before the dock first reads its settings, so it misses no change.
    const placing: readonly string[] = PLACING;
    await Promise.all(
      SETTINGS.map((name) => settings.onChange(name, placing.includes(name) ? relook : relayOut)),
    );
    arrange();
    // A dock that keeps no strip places itself again, shown or not, as its window moves to a
    // monitor of another scale, which sized it at the old one, or the monitors change: at once
    // where the page hears the screen change, and once the desk says they settled. The desk moves
    // one that keeps its strip.
    onScaleChange(settle);
    onScreenChange(settle);
    await window.onMonitorsChange(settle);
    // The way back after the user closes or minimises the dock, which has no taskbar button, and
    // the way to it by keyboard.
    await commands.handle(`${module.id}.show`, enter);
  },
});
