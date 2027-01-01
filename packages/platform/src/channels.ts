import type { Listener } from '@finos/fdc3-standard';
import type { Connection, ProgramInfo } from '@qordia/protocol';

/**
 * Putting the desk's app windows and programs on user channels, as a channel picker does. Needs the
 * `channels.manage` permission.
 */
export interface UserChannels {
  /**
   * Puts the app in the window `instanceId`, open or opening, or the program of that instance, on the
   * user channel `channelId`, or with `null` on none. The app hears of it as if it had joined or left
   * itself. For a window, its `window.channelChanged` event follows.
   */
  join(instanceId: string, channelId: string | null): Promise<void>;
  /**
   * The programs on the desk, each with the user channel it is on: those of native apps that speak
   * FDC3, and of apps of `type` `other`.
   */
  programs(): Promise<ProgramInfo[]>;
  /** Calls `changed` once a program joins the desk or leaves it, or is on another user channel. */
  onProgramsChange(changed: () => void): Promise<Listener>;
}

export function createChannels(connection: Connection): UserChannels {
  return {
    join: (instanceId, channelId) => connection.invoke('join_channel', { instanceId, channelId }),
    programs: () => connection.invoke('list_programs'),
    onProgramsChange: (changed) =>
      connection.watch(({ type }) => {
        if (type === 'programs.changed') {
          changed();
        }
      }),
  };
}
