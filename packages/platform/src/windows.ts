import type { AppMetadata, Listener } from '@finos/fdc3-standard';
import {
  type Connection,
  type Position,
  type Size,
  type WindowEvent,
  type WindowInfo,
  wholePosition,
  wholeSize,
} from '@qordia/protocol';

/** Where a window goes. The desk's manifest and the window system fill in what is left out. */
export interface Placement {
  position?: Position;
  size?: Size;
}

/** An app of the desk, as FDC3 describes it, and the categories its manifest entry gives. */
export interface DeskApp extends AppMetadata {
  /** Such as `market data` or `charts`, as the desk writes them; none if it gives none. */
  categories?: string[];
}

/**
 * The desk's app windows. An app controls its own, and with the `windows.manage` permission
 * every app's. The calls that change a window resolve once the window system has been asked; an
 * event tells when it has happened.
 */
export interface Windows {
  /**
   * The desk's apps that open in windows, in its manifest's order, as FDC3 describes them: id,
   * title, icons and the rest, with their categories. Needs the `apps.launch` permission.
   */
  apps(): Promise<DeskApp[]>;
  /** Opens a window of `appId`. Needs the `apps.launch` permission. */
  open(appId: string, placement?: Placement): Promise<WindowInfo>;
  close(instanceId: string): Promise<void>;
  move(instanceId: string, position: Position): Promise<void>;
  resize(instanceId: string, size: Size): Promise<void>;
  /** Brings a window to the front, with the keyboard. */
  focus(instanceId: string): Promise<void>;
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
    open: (appId, { position, size } = {}) =>
      connection.invoke('launch_app', {
        appId,
        position: position && wholePosition(position),
        size: size && wholeSize(size),
      }),
    close: (instanceId) => connection.invoke('close_window', { instanceId }),
    move: (instanceId, position) =>
      connection.invoke('move_window', { instanceId, position: wholePosition(position) }),
    resize: (instanceId, size) =>
      connection.invoke('resize_window', { instanceId, size: wholeSize(size) }),
    focus: (instanceId) => connection.invoke('focus_window', { instanceId }),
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
