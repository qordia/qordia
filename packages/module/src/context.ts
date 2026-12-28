import type { DesktopAgent, Listener } from '@finos/fdc3-standard';
import type { Strings } from '@qordia/i18n';
import {
  type Auth,
  type DeskSettings,
  type Events,
  type Placement,
  type Theme,
  type UserChannels,
  type Windows,
  type Workspaces,
  createPlatform,
} from '@qordia/platform';
import {
  type Connection,
  type DeskSnapshot,
  type ModuleInfo,
  type Monitor,
  type PlacedWindow,
  type Rect,
  type ReservedEdge,
  type SessionState,
  wholePosition,
  wholeSize,
} from '@qordia/protocol';

import { type Commands, type Dock, createCommands, createDock } from './commands';
import { type IntentChoices, createIntents } from './intents';
import { type Interceptors, createInterceptors } from './interceptors';
import { type ModuleNotifications, createModuleNotifications } from './notifications';
import { pageSize, redrawn } from './redrawn';
import { type Settings, createSettings } from './settings';
import type { ModuleState } from './state';

/**
 * What a module's code gets. Every call rejects with a `QordiaError`. One that needs a permission
 * the module lacks rejects with `permission_denied`, naming the permission and the file to add it
 * to. `Name` is the names of the module's own strings.
 */
export interface ModuleContext<Name extends string = string> {
  /**
   * The module: its id, version and title from its `qordia-module.json`, and the permissions the
   * desk granted it.
   */
  readonly module: ModuleInfo;
  /** The module's own `window.fdc3`. FDC3 knows the module by its id, as its `appId`. */
  readonly fdc3: DesktopAgent;
  /** The module's own window, which starts hidden. */
  readonly window: ThisWindow;
  /**
   * The desk's app windows. Opening one needs `apps.launch`, and controlling any app's needs
   * `windows.manage`.
   */
  readonly windows: Omit<Windows, 'current'>;
  /** What happens to the app windows the module may control. */
  readonly events: Events;
  /** The user's workspaces. Needs `workspaces.manage`. */
  readonly workspaces: Workspaces;
  /** The user's session. Signing out needs `auth.signOut`. */
  readonly auth: ModuleAuth;
  /** The choices the user makes when more than one app can handle an intent. */
  readonly intents: IntentChoices;
  /** Notifications for the user, and showing the desk's as its notification center. */
  readonly notifications: ModuleNotifications;
  /** The commands the desk's modules contribute: running any, and handling the module's own. */
  readonly commands: Commands;
  /** The buttons the desk's modules contribute for a dock. */
  readonly dock: Dock;
  /** Deciding whether each app's broadcast goes on. Needs `broadcasts.intercept`. */
  readonly interceptors: Interceptors;
  /** The settings the module declares, for the signed-in user. */
  readonly settings: Settings;
  /** What the module keeps for the signed-in user. */
  readonly state: ModuleState;
  /** The desk's look, and the user's mode. */
  readonly theme: Theme;
  /**
   * The module's strings in the user's locale: those the desk's theme and string packages give
   * it, over its own from `defineModule`. The module's page loads again when the user picks
   * another locale.
   */
  readonly strings: Strings<Name>;
  /**
   * Every setting of the desk and the key of each command, and the user's own, as a settings page
   * shows them. Needs `settings.manage`.
   */
  readonly deskSettings: DeskSettings;
  /** Putting app windows on user channels, as a channel picker does. Needs `channels.manage`. */
  readonly channels: UserChannels;
  /** What the desk is doing, for a developer. Needs `desk.inspect`, on a desk started with `--dev`. */
  readonly inspector: Inspector;
}

/** The user's session. */
export interface ModuleAuth extends Pick<Auth, 'signOut' | 'onSessionChange'> {
  /** The session now, or `null` on a desk users do not sign in to. */
  getSession(): Promise<SessionState | null>;
  /**
   * Signs the user in through their identity provider, in the system's browser, as the runtime's
   * sign-in page does. Resolves once they have signed in, and rejects when they give up or it
   * fails. For the module that fills the `sign-in` slot, which needs `auth.signIn`.
   */
  signIn(): Promise<void>;
  /** Gives up the sign-in under way, if there is one. Needs `auth.signIn`. */
  cancelSignIn(): Promise<void>;
}

/** What the desk is doing, for a developer. */
export interface Inspector {
  /**
   * The desk as it is now. Rejects with `permission_denied` on a desk not started with `--dev`,
   * and with `unauthenticated` while nobody is signed in.
   */
  snapshot(): Promise<DeskSnapshot>;
}

/**
 * Where the module's window goes, and the parts of it that show, such as a bar and the menu that opens
 * from it. What is not in a part shows what is behind the window, which gets the presses there too.
 *
 * The window moves and changes size at once, and what is in its old and its new place holds still
 * meanwhile, so the page has to keep that where it is on the screen. The call resolves once the page has
 * drawn at its new size. This is so on Windows, for a window with no frame, and with no backdrop: see
 * `window.backdrop` in the module's manifest. Elsewhere all of the window shows.
 */
export interface PartedPlacement extends Required<Placement> {
  /**
   * In logical pixels from the window's top left corner: at most 4, or none for all of it to show. They
   * are for this size: all of the window shows again once it has another, or a call gives a size and no
   * `parts`, or the theme starts to show a backdrop behind it.
   */
  parts: Rect[];
}

/** The module's own window. */
export interface ThisWindow {
  /** Shows the window, and with `focus` gives it the keyboard. */
  show(options?: { focus?: boolean }): Promise<void>;
  /** Hides the window. `window.close()`, and the user closing it, hide it too. */
  hide(): Promise<void>;
  /**
   * Moves the window, resizes its content, or both, in logical pixels as `monitors` gives them. Answers
   * whether only the `parts` it was given show, rather than all of the window.
   */
  setBounds(bounds: Placement | PartedPlacement): Promise<boolean>;
  /** The monitors, the primary one first, in the pixels `setBounds` takes now. */
  monitors(): Promise<Monitor[]>;
  /**
   * Puts the window where `where` says, given the monitors. It moves there first, then asks
   * `where` again: a move to a monitor of another scale changes the pixels the monitors are in.
   * Call it on the window, as `window.place(…)`: it uses the window's `monitors` and `setBounds`.
   */
  place(where: (monitors: Monitor[]) => Required<Placement> | undefined): Promise<void>;
  /**
   * Keeps a strip along `edge` of the primary monitor, `thickness` logical pixels deep (at most
   * 400), for the window while it shows, and puts the window there: other windows then maximise
   * beside it, as beside the taskbar. `null` gives the strip back, as the desk does once the page
   * goes. Resolves with whether the desk keeps strips at all, which only Windows does; elsewhere
   * place the window yourself. Needs `screen.reserve`.
   */
  reserveEdge(reserved: ReservedEdge | null): Promise<boolean>;
  /**
   * Calls `changed` each time what `monitors` answers changes and settles, within about a second,
   * on every system: a monitor comes or goes, the resolution, the taskbar, another app bar or a
   * strip a module keeps changes, or a bar moves to another edge. Not for the monitors as the
   * module starts, so place the window then too. Call `place` again from `changed`; a promise it
   * returns that rejects is logged.
   */
  onMonitorsChange(changed: () => void | Promise<void>): Promise<Listener>;
}

/** The context of the module `module`, whose page has `connection` and `fdc3`. */
export function createContext(
  module: ModuleInfo,
  connection: Connection,
  fdc3: DesktopAgent,
  strings: Strings,
): ModuleContext {
  const {
    windows,
    events,
    workspaces,
    auth,
    notifications,
    channels,
    state,
    theme,
    settings: deskSettings,
  } = createPlatform(connection);
  return {
    module,
    fdc3,
    window: createWindow(connection),
    windows,
    events,
    workspaces,
    auth: {
      ...auth,
      getSession: () => connection.invoke('get_session'),
      signIn: () => connection.invoke('sign_in'),
      cancelSignIn: () => connection.invoke('cancel_sign_in'),
    },
    intents: createIntents(connection),
    notifications: createModuleNotifications(connection, notifications),
    commands: createCommands(connection),
    dock: createDock(connection),
    interceptors: createInterceptors(connection),
    settings: createSettings(connection),
    state,
    theme,
    strings,
    deskSettings,
    channels,
    inspector: { snapshot: () => connection.invoke('inspect_desk') },
  };
}

/**
 * Places the module's window and its parts, and tells the runtime once the page has drawn at its new
 * size, if that waits for it. Answers whether only the parts show.
 */
async function placeParts(connection: Connection, { position, size, parts }: PartedPlacement) {
  const before = pageSize();
  const { cut, waits } = await connection.invoke<PlacedWindow>('place_window', {
    position: wholePosition(position),
    size: wholeSize(size),
    parts: parts.map((part) => ({ ...wholePosition(part), ...wholeSize(part) })),
  });
  if (waits) {
    await redrawn(before);
    await connection.invoke('settle_window');
  }
  return cut;
}

/** Whether `bounds` name the parts of the window that show. A module may give `undefined` for none. */
function hasParts(bounds: Placement | PartedPlacement): bounds is PartedPlacement {
  return (bounds as Partial<PartedPlacement>).parts !== undefined;
}

/** The module's own window, over `connection`. */
function createWindow(connection: Connection): ThisWindow {
  /** The last time the window was placed: with parts, its page draws for that before the next. */
  let last: Promise<unknown> = Promise.resolve();
  const place = async (bounds: Placement | PartedPlacement): Promise<boolean> => {
    if (hasParts(bounds)) {
      return placeParts(connection, bounds);
    }
    const { position, size } = bounds;
    if (position) {
      await connection.invoke('move_window', { position: wholePosition(position) });
    }
    if (size) {
      await connection.invoke('resize_window', { size: wholeSize(size) });
    }
    return false;
  };
  return {
    show: ({ focus = false } = {}) => connection.invoke('show_window', { shown: true, focus }),
    hide: () => connection.invoke('show_window', { shown: false }),
    setBounds(bounds) {
      const next = () => place(bounds);
      const placed = last.then(next, next);
      last = placed;
      return placed;
    },
    monitors: () => connection.invoke('list_monitors'),
    reserveEdge: (reserved) => connection.invoke('reserve_edge', { reserved }),
    onMonitorsChange: (changed) =>
      connection.watch((event) => {
        if (event.type === 'monitors.changed') {
          Promise.resolve(changed()).catch((error: unknown) => {
            console.error('Qordia: a monitors change handler failed', error);
          });
        }
      }),
    async place(where) {
      const moving = where(await this.monitors());
      if (moving === undefined) {
        return;
      }
      await this.setBounds({ position: moving.position });
      const there = where(await this.monitors());
      if (there !== undefined) {
        await this.setBounds(there);
      }
    },
  };
}
