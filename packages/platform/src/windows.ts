import type { AppMetadata, Listener } from '@finos/fdc3-standard';
import {
  type Connection,
  type Position,
  type Size,
  type SnapTo,
  type StartedApp,
  type WindowEvent,
  type WindowInfo,
  type WindowSide,
  wholePosition,
  wholeSize,
} from '@qordia/protocol';

/** Where a window goes. The desk's manifest and the window system fill in what is left out. */
export interface Placement {
  position?: Position;
  size?: Size;
}

/** How a window opens. */
export interface OpenOptions extends Placement {
  /**
   * Where in the app it opens, as a link on the app's first page would have it: `/orders/5`, `?view=orders`
   * or `#/orders`. It stays on the app's own scheme, host and port, and an app from the desk's folder has one
   * page, so its routes begin with `?` or `#`. Another app's route needs `windows.manage` too.
   *
   * It is saved with workspaces, which a team may share, so put no secret in it.
   */
  route?: string;
  /**
   * Opens it at a side of another window that this app controls, and snapped to it. Not together with
   * `position`. If it cannot be snapped there now, or the other window has closed, it opens on its own, and
   * its `snapped` is empty.
   */
  snapTo?: SnapTo;
  /**
   * Opens it as a tab, in front, in the frame of this window, which this app controls. Not together with
   * `position`, `size` or `snapTo`, as a tab has the place of its frame. If it cannot be a tab there now, or
   * the other window has closed, it opens on its own, and its `tabs` is empty.
   */
  tabWith?: string;
}

/** An app of the desk, as FDC3 describes it, and what FDC3 has no field for. */
export interface DeskApp extends AppMetadata {
  /** Such as `market data` or `charts`, as the desk writes them; none if it gives none. */
  categories?: string[];
  /** Whether it is a native app: a program on this computer, which has its own windows. */
  native?: true;
  /**
   * Why a native app cannot start on this computer, for people, if the desk knows: its program is not
   * there, or policy does not allow it. The desk looks as it starts, and each time the app is opened.
   */
  unavailable?: string;
}

/**
 * The desk's app windows. An app controls its own, and with the `windows.manage` permission
 * every app's. The calls that change a window resolve once the window system has been asked; an
 * event tells when it has happened.
 *
 * Windows that share a frame are its tabs. `move`, `resize`, `minimize`, `maximize`, `restore`, `snap` and
 * `unsnap` on one do it to the frame, and reject with the code `conflict` if it has a tab that this app may
 * not control.
 */
export interface Windows {
  /**
   * The desk's apps that `open` takes, in its manifest's order, as FDC3 describes them: id, title,
   * icons and the rest, with their categories. Needs the `apps.launch` permission.
   */
  apps(): Promise<DeskApp[]>;
  /**
   * Opens a window of `appId`, or starts it if it is a native app, which `native` in the answer tells.
   * Needs the `apps.launch` permission.
   *
   * A native app has windows of its own, so it takes no options, is not in `list`, and no other call here
   * takes its instance. It rejects with the code `permission_denied` if policy does not allow its program,
   * `not_found` if that is not there, `unavailable` if Windows does not start it, and `limit_exceeded` if
   * the desk runs 32.
   */
  open(appId: string, options?: OpenOptions): Promise<WindowInfo | StartedApp>;
  close(instanceId: string): Promise<void>;
  /**
   * Moves a window. With `group`, the windows snapped to it move along, and this app has to control them
   * all. That rejects with the code `conflict` if the user is dragging a window, or one of the group is
   * minimised, maximised, snapped by the system or on another virtual desktop. Without `group` it moves
   * alone, and leaves its group if it no longer touches the others.
   */
  move(instanceId: string, position: Position, options?: { group?: boolean }): Promise<void>;
  resize(instanceId: string, size: Size): Promise<void>;
  /** Brings a window to the front, also of the frame that it shares, with the keyboard. Shows a hidden one. */
  focus(instanceId: string): Promise<void>;
  /**
   * Snaps a window to `side` of the window `to`: it goes there, past any other of the group that is in the
   * way, and belongs to that group from then on. This app has to control both. If the screen has no room for
   * it there, the whole group moves over, or gets smaller. Windows only.
   *
   * Rejects with the code `conflict` if there is no room, or only by moving windows that this app may not
   * control, if the user is dragging a window, and if one is minimised, maximised, snapped by the system or
   * on another virtual desktop; `unavailable` if windows do not snap together on this desk; and
   * `limit_exceeded` if the group has 32.
   */
  snap(instanceId: string, to: string, side: WindowSide): Promise<void>;
  /**
   * Takes a window out of its group, and leaves it where it is. Does nothing if it is in none. Rejects with
   * the code `conflict` while the user is dragging a window.
   */
  unsnap(instanceId: string): Promise<void>;
  /**
   * Makes a window a tab of the frame of `onto`, in front, at `index` among its tabs or last. One that has
   * that frame already changes its place there. This app has to control both. Windows only.
   *
   * Rejects with the code `conflict` while the user is dragging a window, and if the user cannot change the
   * size of one of the two; `unavailable` if windows do not share frames on this desk; and `limit_exceeded`
   * if the frame has 32 tabs.
   */
  tab(instanceId: string, onto: string, index?: number): Promise<void>;
  /**
   * Takes a window out of the frame it shares, to `position` or a little aside from it. Does nothing if it
   * shares none. Rejects with the code `conflict` while the user is dragging a window.
   */
  untab(instanceId: string, position?: Position): Promise<void>;
  /**
   * Hides a window from the screen and the taskbar, while its page runs on. It leaves the windows it is
   * snapped to and the frame it shares, which rejects with the code `conflict` while the user is dragging a
   * window. Until it shows, it cannot be snapped, made a tab, minimised, maximised or restored.
   */
  hide(instanceId: string): Promise<void>;
  /** Shows a hidden window where it was, and leaves the keyboard where it is. `focus` shows one too. */
  show(instanceId: string): Promise<void>;
  /** Minimises a window, with those it is snapped to, as its title bar's button does. */
  minimize(instanceId: string): Promise<void>;
  /** Has a window fill its monitor, with the keyboard, as its title bar's button does. */
  maximize(instanceId: string): Promise<void>;
  /**
   * Brings a minimised window back as it was, with those it is snapped to, and puts a maximised one
   * back at its own place. Does nothing while its page is on the full screen, which only the page ends.
   */
  restore(instanceId: string): Promise<void>;
  /** The window this page is in. */
  current(): Promise<WindowInfo>;
  /** The open windows this app controls, in the order they opened. */
  list(): Promise<WindowInfo[]>;
  /** Calls `handler` with everything that happens to a window this app controls. */
  onEvent(instanceId: string, handler: (event: WindowEvent) => void): Promise<Listener>;
}

export function createWindows(connection: Connection): Windows {
  return {
    apps: () => connection.invoke('list_apps'),
    open: (appId, { route, position, size, snapTo, tabWith } = {}) =>
      connection.invoke('launch_app', {
        appId,
        route,
        position: position && wholePosition(position),
        size: size && wholeSize(size),
        snapTo,
        tabWith,
      }),
    close: (instanceId) => connection.invoke('close_window', { instanceId }),
    move: (instanceId, position, { group } = {}) =>
      connection.invoke('move_window', { instanceId, position: wholePosition(position), group }),
    resize: (instanceId, size) =>
      connection.invoke('resize_window', { instanceId, size: wholeSize(size) }),
    focus: (instanceId) => connection.invoke('focus_window', { instanceId }),
    snap: (instanceId, to, side) => connection.invoke('snap_window', { instanceId, to, side }),
    unsnap: (instanceId) => connection.invoke('unsnap_window', { instanceId }),
    tab: (instanceId, onto, index) => connection.invoke('tab_window', { instanceId, onto, index }),
    untab: (instanceId, position) =>
      connection.invoke('untab_window', {
        instanceId,
        position: position && wholePosition(position),
      }),
    hide: (instanceId) => connection.invoke('show_window', { instanceId, shown: false }),
    show: (instanceId) => connection.invoke('show_window', { instanceId, shown: true }),
    minimize: (instanceId) => connection.invoke('minimize_window', { instanceId }),
    maximize: (instanceId) => connection.invoke('maximize_window', { instanceId }),
    restore: (instanceId) => connection.invoke('restore_window', { instanceId }),
    current: () => connection.invoke('current_window'),
    list: () => connection.invoke('list_windows'),
    onEvent: (instanceId, handler) =>
      connection.watch((event) => {
        if ('window' in event && event.window.instanceId === instanceId) {
          handler(event);
        }
      }),
  };
}
