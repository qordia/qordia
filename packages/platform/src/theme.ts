import type { Listener } from '@finos/fdc3-standard';
import type { Connection, ModeChoice, ThemeState } from '@qordia/protocol';

import { follow } from './follow';

/**
 * The desk's look: its theme, resolved for the mode it shows. A page in a window of the desk has
 * its tokens as CSS custom properties already; this is for what CSS cannot reach, such as a chart
 * drawn on a canvas.
 */
export interface Theme {
  get(): Promise<ThemeState>;
  /**
   * Calls `handler` with each new look: the system turns dark, light or high contrast, asks for
   * less motion or changes its accent, the user picks another mode, or another user signs in.
   */
  onChange(handler: (theme: ThemeState) => void): Promise<Listener>;
  /** Calls `handler` with the look now, and with each new one, as `onChange` does. */
  subscribe(handler: (theme: ThemeState) => void): Promise<Listener>;
  /**
   * Picks the user's mode, which follows them to their other computers: `system` follows the
   * system's. High contrast from the system still wins. Rejects with `permission_denied` when
   * machine policy locks the mode, as `locked` says.
   */
  setMode(mode: ModeChoice): Promise<void>;
}

export function createTheme(connection: Connection): Theme {
  const get = (): Promise<ThemeState> => connection.invoke('get_theme');
  const onChange: Theme['onChange'] = (handler) =>
    connection.watch((event) => {
      if (event.type === 'theme.changed') {
        handler(event.theme);
      }
    });
  return {
    get,
    onChange,
    subscribe: (handler) => follow(onChange, get, handler),
    setMode: (mode) => connection.invoke('set_theme_mode', { mode }),
  };
}
