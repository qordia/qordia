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
  type WindowInfo,
  defineModule,
} from '@qordia/module';
import { adoptKit, focusKey, onScaleChange, redraw, serially } from '@qordia/ui-kit';

import { grip } from './grip';
import { type Bar, PLACING, SETTINGS } from './look';
import { CSS, type WindowActions, group, signOutTile, tile, windowEntry } from './parts';
import { failed, placement } from './placement';
import { type OwnStrings, english } from './strings';

/** The events after which the dock lists the open windows again. */
const CHANGES = ['app.launched', 'app.closed', 'window.channelChanged'] as const;

/** What the dock's code gets, its own strings named. */
type Context = ModuleContext<keyof typeof english>;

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

export default defineModule({
  strings: { en: english },
  async activate(ctx) {
    adoptKit(CSS);
    const { module, settings, window, commands, strings } = ctx;
    const bar = await barOf(ctx);
    document.body.replaceChildren(bar.main);
    const { settle, arrange, enter, relook, relayOut, movable } = placement(ctx, bar);
    bar.main.prepend(grip(strings, movable));
    // Listening before the dock first reads its settings, so it misses no change.
    const placing: readonly string[] = PLACING;
    await Promise.all(
      SETTINGS.map((name) => settings.onChange(name, placing.includes(name) ? relook : relayOut)),
    );
    arrange();
    // A floating dock is as long as its buttons need, which come and go. The bar of one along an edge
    // always fits its window.
    const { main } = bar;
    new ResizeObserver(() => {
      if (Math.abs(main.offsetWidth - globalThis.innerWidth) > 1) {
        settle();
      }
    }).observe(main);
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
